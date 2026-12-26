import Contract
import Foundation
import Ports
import SurfacesShared
import SwiftUI

private let pollMs: UInt64 = 200
private let raisedBottom: CGFloat = 220
private let restingBottom: CGFloat = 70

/// Sidecar subtitle languages discovered by Core, shaped as tracks beside the stream's own.
func coreSidecarTracks(for play: PlayView?) -> [Track] {
    let activeId = activeSidecarFileId(for: play)
    return sidecarLanguages(for: play).compactMap { lang in
        guard let first = lang.files.first else { return nil }
        let selected = activeId != nil && lang.files.contains { $0.id == activeId }
        return Track(id: first.id, label: lang.label, lang: lang.lang, selected: selected)
    }
}

/// The active sidecar cue line, fetched from `/v1/subtitles/{fileId}` and drawn over the picture.
struct SideLine: View {
    let shell: Shell
    let fileId: String?
    let positionMs: Int64
    let raised: Bool

    @State private var cues: [Cue] = []
    @State private var liveMs: Int64? = nil

    var body: some View {
        let line = activeCueText(in: cues, at: liveMs ?? positionMs)
        ZStack {
            if let line {
                Text(line)
                    .brand(40).lines(40, 50)
                    .foregroundStyle(.white)
                    .multilineTextAlignment(.center)
                    .padding(.horizontal, 16.ref)
                    .padding(.vertical, 6.ref)
                    .background(Color.black.opacity(0.6), in: shapeOf(Round.chip))
                    .frame(maxWidth: 1500.ref)
            }
        }
        .padding(.bottom, (raised ? raisedBottom : restingBottom).ref)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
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
                try? await Task.sleep(nanoseconds: pollMs * 1_000_000)
            }
        }
    }
}
