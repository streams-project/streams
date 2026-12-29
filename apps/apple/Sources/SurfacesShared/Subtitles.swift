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

/// True when a BCP-47 / ISO-639 subtitle language code reads right-to-left.
public func isSubtitleLanguageRTL(_ lang: String?) -> Bool {
    guard let lang, !lang.isEmpty else { return false }
    let base = lang.lowercased().split(whereSeparator: { $0 == "-" || $0 == "_" }).first.map(String.init) ?? lang.lowercased()
    return base == "ar" || base == "he" || base == "iw" || base == "fa" || base == "ur"
}

/// Viewer subtitle appearance preferences parsed from `ProfileSettings.subtitleStyle`.
/// Keeps sidecar subtitle overlays consistent with the player port's embedded `wordsLook(...)`.
public struct SubtitleStyleConfig: Equatable, Sendable {
    public let sizeIndex: Int
    public let colorHex: String
    public let background: String

    public static let standard = SubtitleStyleConfig(sizeIndex: 1, colorHex: "#ffffff", background: "none")

    public init(sizeIndex: Int = 1, colorHex: String = "#ffffff", background: String = "none") {
        self.sizeIndex = min(max(sizeIndex, 0), 2)
        self.colorHex = colorHex
        self.background = background
    }

    public init(from map: [String: String]?) {
        let style = map ?? [:]
        let size = Int(style["size"] ?? "") ?? 1
        let color = style["color"] ?? "#ffffff"
        let bg = style["background"] ?? "none"
        self.init(sizeIndex: size, colorHex: color, background: bg)
    }

    /// Relative scale multiplier matching `AvPlayer.wordSizes` (`80%`, `100%`, `130%`).
    public var fontScale: CGFloat {
        switch sizeIndex {
        case 0: return 0.8
        case 2: return 1.3
        default: return 1.0
        }
    }

    public var foregroundColor: Color {
        switch colorHex.lowercased() {
        case "yellow", "#ffff00", "#ffd54f":
            return Color(red: 1.0, green: 0.835, blue: 0.31)
        case "black", "#000000":
            return .black
        default:
            if colorHex.hasPrefix("#"), colorHex.count == 7, let value = Int(colorHex.dropFirst(), radix: 16) {
                return Color(
                    red: Double((value >> 16) & 0xFF) / 255.0,
                    green: Double((value >> 8) & 0xFF) / 255.0,
                    blue: Double(value & 0xFF) / 255.0
                )
            }
            return .white
        }
    }

    public var hasSolidBackground: Bool {
        background.lowercased() == "black"
    }
}

/// Finds all active cue lines whose `startMs...endMs` window covers `positionMs`, joined with `"\n"`.
///
/// Scanning active cues (rather than stopping at the first binary-search hit) ensures overlapping
/// dual-speaker cues and slightly unsorted subtitle files are never silently dropped.
public func activeCueText(in cues: [Cue], at positionMs: Int64) -> String? {
    guard !cues.isEmpty, positionMs >= 0 else { return nil }
    let pos = UInt64(positionMs)
    var lines: [String] = []
    for cue in cues {
        if pos >= cue.startMs && pos <= cue.endMs && !cue.text.isEmpty {
            lines.append(cue.text)
        }
    }
    return lines.isEmpty ? nil : lines.joined(separator: "\n")
}

/// Fetches `/v1/subtitles/{fileId}` via `shell.ask` when Core selects a sidecar subtitle file and
/// renders the active cue (`startMs...endMs`) over the video stage.
public struct SidecarSubtitleOverlay: SwiftUI.View {
    let shell: Shell
    let fileId: String?
    let languageCode: String?
    let positionMs: Int64
    let bottomPadding: CGFloat
    let fontSize: CGFloat
    let style: SubtitleStyleConfig

    @State private var cues: [Cue] = []
    @State private var liveMs: Int64? = nil

    public init(
        shell: Shell,
        fileId: String?,
        languageCode: String? = nil,
        positionMs: Int64,
        bottomPadding: CGFloat = 96,
        fontSize: CGFloat = 20,
        style: SubtitleStyleConfig = .standard
    ) {
        self.shell = shell
        self.fileId = fileId
        self.languageCode = languageCode
        self.positionMs = positionMs
        self.bottomPadding = bottomPadding
        self.fontSize = fontSize
        self.style = style
    }

    public var body: some SwiftUI.View {
        let currentMs = liveMs ?? positionMs
        let line = activeCueText(in: cues, at: currentMs)
        let scaledSize = (fontSize * style.fontScale).rounded()
        let isRTL = isSubtitleLanguageRTL(languageCode)

        ZStack {
            if let line {
                VStack {
                    Spacer(minLength: 0)
                    Text(line)
                        .brand(BrandFont.fixed(scaledSize), 600)
                        .foregroundStyle(style.foregroundColor)
                        .multilineTextAlignment(.center)
                        .shadow(color: style.hasSolidBackground ? .clear : .black.opacity(0.9), radius: 3, x: 0, y: 1)
                        .padding(.horizontal, 16)
                        .padding(.vertical, 8)
                        .background(
                            Color.black.opacity(style.hasSolidBackground ? 0.92 : 0.62),
                            in: RoundedRectangle(cornerRadius: Corner.chip, style: .continuous)
                        )
                        .padding(.horizontal, 32)
                        .padding(.bottom, bottomPadding)
                        .environment(\.layoutDirection, isRTL ? .rightToLeft : .leftToRight)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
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
                try? await Task.sleep(nanoseconds: 100_000_000)
            }
        }
    }
}
