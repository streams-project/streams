import Contract
import Ports
import SwiftUI

extension TitleKey {
    /// The two parts of a title's key as the service's addresses write them: `tv/1399`.
    var path: String { rawValue.replacingOccurrences(of: ":", with: "/") }
}

/// Plays a title from where the viewer left it: a film from its place, a series from the episode
/// they are in, or from its first.
@MainActor
func playTitle(_ shell: Shell, _ data: TitleDetail) {
    if !data.isSeries {
        shell.go(Address.watch + data.path)
        return
    }
    if data.hasResume, data.resume.hasEpisode {
        shell.go("\(Address.watch)\(data.path)/\(data.resume.episode.season)/\(data.resume.episode.episode)")
        return
    }
    let number = data.seasons.first?.number ?? 1
    Task {
        let season = await shell.read("/v1/titles/\(data.path)/seasons/\(number)", as: Season.self)
        let first = season?.episodes.first?.number ?? 1
        shell.go("\(Address.watch)\(data.path)/\(number)/\(first)")
    }
}

/// Plays what a tile stands for. A tile of a row the viewer is part way through carries its
/// episode; any other series is asked about first, because its tile does not say where to begin.
@MainActor
func playTile(_ shell: Shell, _ tile: Tile) {
    guard tile.isSeries else {
        shell.go(watchAddress(tile.title))
        return
    }
    if tile.hasEpisode {
        shell.go("\(watchAddress(tile.title))/\(tile.episode.season)/\(tile.episode.episode)")
        return
    }
    Task {
        if let detail = await shell.read("/v1/titles/\(tile.title.path)", as: TitleDetail.self) {
            playTitle(shell, detail)
        } else {
            shell.go(titleAddress(tile.title))
        }
    }
}

@MainActor
func list(_ shell: Shell, _ title: TitleKey, _ inList: Bool) {
    shell.act(.command(ActionCommand(command: .list(CommandList(inList: inList, title: title)))))
}

@MainActor
func rate(_ shell: Shell, _ title: TitleKey, _ rating: Rating?) {
    shell.act(.command(ActionCommand(command: .rate(CommandRate(rating: rating, title: title)))))
}

/// The three ratings in the order they are offered, with the words and pictures they share with the
/// player and the television.
struct RatingChoice: Identifiable {
    let rating: Rating
    let word: String
    let icon: String
    var id: String { word }

    static let all = [
        RatingChoice(rating: .down, word: "player.down", icon: "icon_thumb_down"),
        RatingChoice(rating: .up, word: "player.up", icon: "icon_thumb_up"),
        RatingChoice(rating: .love, word: "player.love", icon: "icon_love"),
    ]
}

/// What else can be done with a title in the Continue Watching row (reference: a sheet with its
/// name, its page, the three ratings and a way to take it out of the row).
struct TitleOptions: View {
    let shell: Shell
    let tile: Tile
    let removed: () -> Void
    @Environment(Place.self) private var place: Place?
    @State private var rating: Rating? = nil

    var body: some View {
        let words = shell.seen.words
        FootSheet(title: tile.name, closeSays: words["say.close"] ?? "") {
            SheetLine(icon: "icon_info", word: words[tile.isSeries ? "title.episodes_more" : "common.more_info"] ?? "") {
                place?.close()
                shell.go(titleAddress(tile.title))
            }
            ForEach(RatingChoice.all) { choice in
                let chosen = rating == choice.rating
                SheetLine(icon: chosen ? choice.icon + "_filled" : choice.icon, word: words[choice.word] ?? "", chosen: chosen) {
                    rating = chosen ? nil : choice.rating
                    rate(shell, tile.title, rating)
                    place?.close()
                }
            }
            SheetLine(icon: "", word: words["row.continue.remove"] ?? "") {
                place?.close()
                removed()
            }
        }
        .task {
            let detail = await shell.read("/v1/titles/\(tile.title.path)", as: TitleDetail.self)
            if let detail, detail.hasRating, rating == nil { rating = detail.rating }
        }
    }
}

extension Seen {
    /// Takes a title out of the page in view at once; the service is told by a command beside it.
    @MainActor
    func drop(_ title: TitleKey, from kind: SectionKind) {
        guard var page = screen else { return }
        for at in page.sections.indices where page.sections[at].kind == kind {
            page.sections[at].tiles.removeAll { $0.title == title }
        }
        screen = page
    }
}
