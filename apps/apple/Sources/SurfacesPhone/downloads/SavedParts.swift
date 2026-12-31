import Contract
import Ports
import SurfacesShared
import SwiftUI

extension Seen {
    /// The words of the interface, or the ones built in for a run that has not reached the server.
    var anyWords: [String: String] {
        BuiltInWords.of(language).merging(words.filter { !$0.value.isEmpty }) { _, sent in sent }
    }

    var saved: [DownloadView] { downloads?.items ?? [] }

    func savedOf(_ title: TitleKey, _ episode: EpisodeRef? = nil) -> DownloadView? {
        saved.first { $0.title == title && $0.which == episode }
    }
}

extension DownloadView {
    var which: EpisodeRef? { hasEpisode ? episode : nil }

    /// The share of the file that is here, or nothing while its size is not known.
    var share: Double? {
        hasTotalBytes && totalBytes > 0 ? min(1, Double(bytes) / Double(totalBytes)) : nil
    }

    /// How a download is doing, in words. A whole one says its size.
    @MainActor
    func stateWords(_ words: [String: String]) -> String {
        let part = hasTotalBytes
            ? (words["downloads.progress"] ?? "").fill("at", fileSize(words, bytes)).fill("size", fileSize(words, totalBytes)) : ""
        switch state {
        case .queued: return words["downloads.queued"] ?? ""
        case .running: return part.isEmpty ? words["player.downloading"] ?? "" : part
        case .paused: return [words["player.paused"] ?? "", part].filter { !$0.isEmpty }.joined(separator: " · ")
        case .waitingWifi: return words["downloads.waiting_wifi"] ?? ""
        case .waitingConnection: return words["downloads.waiting_connection"] ?? ""
        case .noRoom: return words["downloads.no_room"] ?? ""
        case .failed: return words["player.download_failed"] ?? ""
        case .done: return hasTotalBytes ? fileSize(words, totalBytes) : words["player.downloaded"] ?? ""
        case .expired: return words["downloads.expired"] ?? ""
        default: return ""
        }
    }

    /// True for one that waits for the viewer to do something about it.
    var stopped: Bool { [.noRoom, .failed, .expired].contains(state) }
}

let savedArtworkBox = CGSize(width: 130, height: 80)

/// What the list draws for it with no connection.
func cardOf(_ detail: TitleDetail, _ episode: Episode?, scale: CGFloat = 1) -> DownloadCard {
    .with {
        $0.name = detail.name
        let pixels = pictureWidth(savedArtworkBox.width, scale)
        if let picture = episode.flatMap({ wide($0.images, pixels: pixels) }) ?? wide(detail.images, pixels: pixels) {
            $0.image = picture
        }
        if let episode {
            if !episode.name.isEmpty { $0.episodeName = episode.name }
            if episode.runtimeMin > 0 { $0.runtimeMin = episode.runtimeMin }
        } else if detail.runtimeMin > 0 {
            $0.runtimeMin = detail.runtimeMin
        }
    }
}

func episodeMark(_ episode: EpisodeRef) -> String { "S\(number(episode.season)):E\(number(episode.episode))" }

/// A size as the phone's own settings count it: a thousand to the next step, a tenth only in GB.
@MainActor
func fileSize(_ words: [String: String], _ bytes: UInt64) -> String {
    let tenths = (bytes + 50_000_000) / 100_000_000
    if tenths < 10 { return (words["size.mb"] ?? "").fill("n", (bytes + 999_999) / 1_000_000) }
    let dot = Locale(identifier: Speaking.code).decimalSeparator ?? "."
    let size = tenths >= 100 || tenths % 10 == 0 ? "\((tenths + 5) / 10)" : "\(tenths / 10)\(dot)\(tenths % 10)"
    return (words["size.gb"] ?? "").fill("n", number(size))
}

extension Shell {
    @MainActor
    func keep(_ op: DownloadOp, _ title: TitleKey, _ episode: EpisodeRef?, _ card: DownloadCard? = nil) {
        act(Action.with {
            $0.download = .with {
                $0.op = op
                $0.title = title
                if let episode { $0.episode = episode }
                if let card { $0.card = card }
            }
        })
    }
}

/// The mark of one download: a plain arrow for none, a ring that fills with the bytes that came, a
/// tick in a full ring when it is whole, and the arrow round again when it needs another try.
struct DownloadMark: View {
    let item: DownloadView?
    var size: CGFloat = 24

    var body: some View {
        if let item, !item.stopped {
            let whole = item.state == .done
            ZStack {
                Circle().strokeBorder(.white.opacity(0.3), lineWidth: 2)
                Circle().inset(by: 1).trim(from: 0, to: whole ? 1 : item.share ?? 0)
                    .stroke(Accent, style: StrokeStyle(lineWidth: 2, lineCap: .round))
                    .rotationEffect(.degrees(-90))
                Icon(whole ? "icon_check" : item.state == .running ? "icon_pause" : "icon_download", size * 0.54, tint: .white)
            }
            .frame(width: size, height: size)
        } else {
            Icon(item == nil ? "icon_download" : "icon_restart", size, tint: .white)
        }
    }
}

/// What can be done with a download, by how it is doing.
struct DownloadSheet: View {
    let shell: Shell
    let words: [String: String]
    let item: DownloadView
    let play: () -> Void
    @Environment(Place.self) private var place: Place?

    var body: some View {
        FootSheet(title: name, closeSays: words["say.close"] ?? "") {
            switch item.state {
            case .done:
                SheetLine(icon: "icon_play", word: words["player.open_download"] ?? "") { place?.close(); play() }
                line("icon_erase", "player.delete_download", .remove)
            case .paused:
                line("icon_download", "downloads.resume", .resume)
                line("icon_erase", "downloads.cancel", .remove)
            case .expired:
                line("icon_restart", "downloads.again", .add)
                line("icon_erase", "player.delete_download", .remove)
            case .failed, .noRoom:
                line("icon_restart", "say.try_again", .add)
                line("icon_erase", "downloads.cancel", .remove)
            default:
                line("icon_pause", "downloads.pause", .pause)
                line("icon_erase", "downloads.cancel", .remove)
            }
        }
    }

    private var name: String {
        guard let episode = item.which else { return item.card.name }
        return [episodeMark(episode), item.card.episodeName].filter { !$0.isEmpty }.joined(separator: " ")
    }

    private func line(_ icon: String, _ word: String, _ op: DownloadOp) -> some View {
        SheetLine(icon: icon, word: words[word] ?? "") {
            shell.keep(op, item.title, item.which, item.card)
            place?.close()
        }
    }
}

/// Whether the server lets this title, or every episode of it, be kept here. The answer is the server's.
@MainActor
func canSave(_ shell: Shell, _ seen: Seen, _ title: TitleKey) async -> Bool {
    guard shell.downloads != nil, seen.downloads != nil else { return false }
    return await shell.read("/v1/titles/\(title.path)/download", as: DownloadOffer.self)?.hasTotalBytes == true
}

/// Keeps the title here, under Play and as wide as it: a film, or the episode Play would start. Once
/// it is on the list the button says how it is doing and opens what can be done about it.
struct SaveButton: View {
    let shell: Shell
    let seen: Seen
    let data: TitleDetail
    @Environment(Place.self) private var place: Place?
    @Environment(\.displayScale) private var scale
    @State private var episode: Episode?

    private var next: EpisodeRef? { data.hasResume && data.resume.hasEpisode ? data.resume.episode : nil }
    private var season: UInt32? { next?.season ?? data.seasons.first?.number }

    var body: some View {
        let words = seen.anyWords
        let which = episode.flatMap { here in season.map { season in EpisodeRef.with { $0.season = season; $0.episode = here.number } } }
        // A stack and not a group: work hung on a group with nothing in it is never begun.
        VStack(spacing: 0) {
            // The episode's own name and picture go on the list with it, so the button waits for them.
            if !data.isSeries || which != nil {
                let held = seen.savedOf(data.title, which)
                Button {
                    if let held {
                        place?.show { DownloadSheet(shell: shell, words: words, item: held) { Task { await place?.open(shell, held) } } }
                    } else {
                        shell.keep(.add, data.title, which, cardOf(data, episode, scale: scale))
                    }
                } label: {
                    HStack(spacing: 8) {
                        DownloadMark(item: held, size: 22)
                        Text(label(held, which, words)).brand(16, 700).foregroundStyle(.white).lineLimit(1).minimumScaleFactor(0.8)
                    }
                    .padding(.horizontal, 16)
                    .frame(maxWidth: 820)
                    .frame(minHeight: 48)
                    .background(Raised, in: RoundedRectangle(cornerRadius: min(Corner.button, 24)))
                }
                .buttonStyle(Pressed())
                .saysItsWords()
            }
        }
        .task(id: "\(data.path) \(season ?? 0) \(next?.episode ?? 0)") {
            guard data.isSeries, let season else { return }
            let found = await shell.read("/v1/titles/\(data.path)/seasons/\(season)", as: Season.self)?.episodes ?? []
            episode = next.map { next in found.first { $0.number == next.episode } } ?? found.first
        }
    }

    private func label(_ held: DownloadView?, _ which: EpisodeRef?, _ words: [String: String]) -> String {
        guard let held else {
            return which.map { (words["downloads.episode"] ?? "").fill("episode", episodeMark($0)) } ?? words["player.download"] ?? ""
        }
        return held.state == .done ? words["player.downloaded"] ?? "" : held.stateWords(words)
    }
}

/// The arrow at the end of an episode's row, or how its download is doing.
struct SaveArrow: View {
    let shell: Shell
    let seen: Seen
    let data: TitleDetail
    let season: UInt32
    let episode: Episode
    @Environment(Place.self) private var place: Place?
    @Environment(\.displayScale) private var scale

    var body: some View {
        let words = seen.anyWords
        let which = EpisodeRef.with { $0.season = season; $0.episode = episode.number }
        let held = seen.savedOf(data.title, which)
        Button {
            if let held {
                place?.show { DownloadSheet(shell: shell, words: words, item: held) { Task { await place?.open(shell, held) } } }
            } else {
                shell.keep(.add, data.title, which, cardOf(data, episode, scale: scale))
            }
        } label: {
            DownloadMark(item: held).frame(width: 48, height: 48)
        }
        .buttonStyle(Pressed())
        .says((words["downloads.episode"] ?? "").fill("episode", episodeMark(which)), state: held?.stateWords(words) ?? "")
    }
}
