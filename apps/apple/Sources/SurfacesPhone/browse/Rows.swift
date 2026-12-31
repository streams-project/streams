import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The rows a page shows, in the server's order.
public let rowKinds: Set<SectionKind> = [.row, .ranked, .continue, .grid]

/// Tiles on the reference: 119 x 166.6 pt (1 : 1.400), every row the same. The first row is not
/// taller (phone/00-netflix-phone-measurements.md section 3, 2026-11-11).
public let tileWide: CGFloat = PhoneTokens.tileWidth
public let tileHigh: CGFloat = PhoneTokens.tileHeight

/// Between tiles, and the row's start from the screen's edge (reference: 5.9 and 12.1 pt).
private let tileGap: CGFloat = PhoneTokens.tileGap
private let rowStart: CGFloat = PhoneTokens.rowEdge

/// One row: its name over a sideways list of tiles (reference: the name 34.3 pt high, bold, 18 pt; 4 pt
/// to the tiles; 12 pt to the next row). A Top 10 row stands a large outlined place beside each tile, and
/// Continue Watching shows how far each title is and what else can be done with it. A row the server
/// holds more of asks for the rest as its end comes near.
public struct SectionRow: View {
    public let pictures: Pictures
    public let section: Contract.Section
    public let words: [String: String]
    public let open: (Tile) -> Void
    public var play: ((Tile) -> Void)? = nil
    public var options: ((Tile) -> Void)? = nil
    /// Opens the whole of the row on a page of its own; only My List has one.
    public var seeAll: (() -> Void)? = nil
    /// The server a tile's own page stands on, given where each tile can be shared from the row.
    public var shareFrom: String? = nil
    public var more: ((String) async -> More?)? = nil

    @State private var gained: [Tile] = []
    @State private var next: String? = nil
    @State private var asking = false
    @Environment(\.tileBox) private var box

    public init(
        pictures: Pictures,
        section: Contract.Section,
        words: [String: String],
        open: @escaping (Tile) -> Void,
        play: ((Tile) -> Void)? = nil,
        options: ((Tile) -> Void)? = nil,
        seeAll: (() -> Void)? = nil,
        shareFrom: String? = nil,
        more: ((String) async -> More?)? = nil
    ) {
        self.pictures = pictures
        self.section = section
        self.words = words
        self.open = open
        self.play = play
        self.options = options
        self.seeAll = seeAll
        self.shareFrom = shareFrom
        self.more = more
    }

    public var body: some View {
        let tiles = section.tiles + gained

        if !tiles.isEmpty {
            VStack(alignment: .leading, spacing: 4) {
                if section.hasTitle, !section.title.isEmpty { name(section.title) }

                ScrollView(.horizontal, showsIndicators: false) {
                    LazyHStack(alignment: .top, spacing: tileGap) {
                        ForEach(Array(tiles.enumerated()), id: \.offset) { index, tile in
                            card(tile, index)
                                .onAppear { if index >= tiles.count - 4 { readMore() } }
                        }
                    }
                    .padding(.horizontal, rowStart)
                }
            }
            .padding(.bottom, 12)
            .onChange(of: section.cursor) { _, _ in
                gained = []
                next = nil
            }
        }
    }

    private func name(_ title: String) -> some View {
        HStack(spacing: 8) {
            Text(title)
                .brand(18, 700)
                .foregroundStyle(.white)
                .lineLimit(1)
                .truncationMode(.tail)
                .accessibilityAddTraits(.isHeader)
                .frame(maxWidth: .infinity, alignment: .leading)
            if let seeAll {
                Button(action: seeAll) {
                    HStack(spacing: PhoneTokens.rowSeeAllGap) {
                        Text(words["row.see_all"] ?? "").brand(PhoneTokens.rowSeeAllSize, 700).foregroundStyle(.white).lineLimit(1)
                        Onward(size: PhoneTokens.rowSeeAllIcon)
                    }
                    .frame(minWidth: 44, minHeight: PhoneTokens.rowTitleHeight, alignment: .trailing)
                }
                .buttonStyle(Pressed())
                .says((words["say.see_all"] ?? "").fill("row", title))
            }
        }
        .padding(.horizontal, rowStart)
        .frame(minHeight: 34)
    }

    @ViewBuilder
    private func card(_ tile: Tile, _ index: Int) -> some View {
        let rank = tile.badges.first(where: { $0.hasRank }).map { Int($0.rank) }
        switch section.kind {
        case .ranked:
            RankedTileCard(pictures: pictures, rank: rank ?? index + 1, tile: tile, words: words, open: { open(tile) })
        case .continue:
            ContinueCard(
                pictures: pictures, tile: tile, words: words,
                play: { (play ?? open)(tile) }, openInfo: { open(tile) }, options: { options?(tile) }
            )
        default:
            VStack(spacing: 0) {
                TileCard(pictures: pictures, tile: tile, rank: rank, words: words, square: shareFrom != nil, open: { open(tile) })
                if let shareFrom {
                    ShareTitle(server: shareFrom, title: tile.title, name: tile.name, says: sayBoth(words["title.share"], tile.name)) {
                        HStack(spacing: PhoneTokens.likedShareGap) {
                            Icon("icon_share", PhoneTokens.likedShareIcon)
                            Text(words["title.share"] ?? "").brand(PhoneTokens.likedShareTextSize, 500).foregroundStyle(.white).lineLimit(1)
                        }
                        .frame(width: box.width, height: grown(PhoneTokens.likedShareHeight))
                    }
                }
            }
            .background(Plate)
            .clipShape(RoundedRectangle(cornerRadius: Corner.card))
        }
    }

    private func readMore() {
        guard let more, !asking, let cursor = next ?? (section.hasCursor ? section.cursor : nil), !cursor.isEmpty else { return }
        asking = true
        Task {
            let part = await more(cursor)
            asking = false
            // An answer with nothing in it ends the row, whatever cursor it carries.
            gained += part?.tiles ?? []
            next = (part?.tiles.isEmpty ?? true) || part?.hasCursor != true ? "" : part?.cursor
        }
    }
}

/// Top 10 row item: a large outlined place beside the tile, its foot on the tile's and its end behind the
/// tile's edge (reference: 178.3 wide, the place's box 59.3). Digits follow the language.
///
/// Internal rather than private so a test can host one: nothing inside a SwiftUI `ScrollView`
/// reaches the accessibility tree in a test process with no scene (measured 2026-11-12), and every
/// tile on this surface is drawn inside one.
struct RankedTileCard: View {
    let pictures: Pictures
    let rank: Int
    let tile: Tile
    let words: [String: String]
    let open: () -> Void
    @Environment(\.tileBox) private var box

    var body: some View {
        let beside = box.width * 0.498
        ZStack(alignment: .bottomLeading) {
            // The place is part of what the tile itself says, through `say.ranked`.
            RankNumeral(text: rankFigures(rank), box: CGSize(width: beside + box.width * 0.16, height: box.height * 0.62))
                .decoration()
            TileCard(
                pictures: pictures, tile: tile, rank: nil, words: words,
                says: (words["say.ranked"] ?? "").fill("rank", rank).fill("title", tile.name), open: open
            )
            .padding(.leading, beside)
        }
        .frame(width: beside + box.width, height: box.height, alignment: .bottomLeading)
    }
}

/// What is drawn for a place: the same figures in every language. What a tile says of its place is in
/// the language's own digits.
func rankFigures(_ rank: Int) -> String { String(rank) }

/// The place as an outline, dark inside, in the brand's own face, drawn as wide as it needs and no
/// wider than its box: two digits are drawn closer. It ends at the side its tile stands on.
struct RankNumeral: View {
    let text: String
    let box: CGSize
    @Environment(\.layoutDirection) private var way

    var body: some View {
        Canvas { context, size in
            // The face builds a 4 out of parts that lie over one another; only its edge is drawn.
            let drawn = BrandFont.outline(text, 200, 800).path.normalized(using: .winding)
            let own = drawn.boundingBoxOfPath
            guard own.width > 0, own.height > 0 else { return }
            let line: CGFloat = 2
            let up = (size.height - line * 2) / own.height
            let along = min(up, (size.width - line * 2) / own.width)
            // Glyphs stand up from their line; a canvas runs down.
            let left = way == .rightToLeft ? line : size.width - line - own.width * along
            var place = CGAffineTransform(translationX: left, y: size.height - line)
                .scaledBy(x: along, y: -up)
                .translatedBy(x: -own.minX, y: -own.minY)
            guard let path = drawn.copy(using: &place) else { return }
            context.fill(Path(path), with: .color(Back))
            context.stroke(Path(path), with: .color(.white.opacity(0.55)), style: StrokeStyle(lineWidth: line, lineJoin: .round))
        }
        .frame(width: box.width, height: box.height)
        // A number is read left to right on every page.
        .environment(\.layoutDirection, .leftToRight)
    }
}

/// How far through a title the viewer is: a line, filled in the brand's colour from the start.
struct WatchedLine: View {
    let percent: Int
    var high: CGFloat = 3

    var body: some View {
        GeometryReader { room in
            ZStack(alignment: .leading) {
                Color.white.opacity(0.35)
                Accent.frame(width: room.size.width * CGFloat(min(max(percent, 0), 100)) / 100)
            }
        }
        .frame(height: high)
        .clipShape(Capsule())
    }
}

/// The white triangle in a ringed disc that says a picture plays.
struct PlayDisc: View {
    var size: CGFloat = PhoneTokens.continuePlayDisc
    var iconSize: CGFloat? = nil

    var body: some View {
        Icon("icon_play", iconSize ?? (size * 0.45))
            .frame(width: size, height: size)
            .background(Color.black.opacity(0.55), in: Circle())
            .overlay(Circle().strokeBorder(.white.opacity(0.9), lineWidth: 1.5))
            .decoration()
    }
}

/// Continue Watching tile: the picture plays, and under it stand how far the viewer is, the title's
/// page and what else can be done (reference: a 40 disc on the picture, then the line, then the two
/// controls either side of a hair line, 52 high in all).
///
/// Internal rather than private for the same reason as `RankedTileCard`.
struct ContinueCard: View {
    let pictures: Pictures
    let tile: Tile
    let words: [String: String]
    let play: () -> Void
    let openInfo: () -> Void
    let options: () -> Void
    @Environment(\.tileBox) private var box

    var body: some View {
        let percent = tile.hasPercent ? Int(tile.percent) : 0

        VStack(spacing: 0) {
            Button(action: play) {
                Art(pictures, images: tile.images, box: box, kind: .tall)
                    .frame(width: box.width, height: box.height)
                    .overlay { PlayDisc() }
            }
            .buttonStyle(Pressed())
            // The line under the picture is how far through the title the viewer is, and it is the
            // one thing on this tile a person listening cannot see at all.
            .says(percent > 0 ? (words["say.watched"] ?? "").fill("title", tile.name).fill("percent", percent) : tile.name)

            WatchedLine(percent: percent, high: PhoneTokens.continueProgressHeight)
                .padding(.horizontal, PhoneTokens.continueProgressPadX)
                .padding(.top, PhoneTokens.continueProgressPadTop)
                .decoration()

            HStack(spacing: 0) {
                Button(action: openInfo) {
                    Icon("icon_info", PhoneTokens.continueIconInfo).frame(maxWidth: .infinity, minHeight: PhoneTokens.continueFootHeight)
                }
                .buttonStyle(Pressed())
                .says(sayBoth(words["common.more_info"], tile.name))
                Rectangle().fill(Color.white.opacity(0.2)).frame(width: PhoneTokens.continueDividerWidth, height: PhoneTokens.continueDividerHeight)
                Button(action: options) {
                    Icon("icon_more", PhoneTokens.continueIconMore).frame(maxWidth: .infinity, minHeight: PhoneTokens.continueFootHeight)
                }
                .buttonStyle(Pressed())
                .says(sayBoth(words["say.more_options"], tile.name))
            }
        }
        .frame(width: box.width)
        .background(Plate)
        .clipShape(RoundedRectangle(cornerRadius: Corner.card))
    }
}

/// One tile: the title's tall picture, rounded by the brand.
///
/// A tile draws a picture and sometimes a mark over it, and no words of its own. The title's name
/// is the tile: it is the one thing a reader has to hear, and it comes from the answer, so it needs
/// no key. `says` is for a row that has more to say about the tile than its name - its place in a
/// Top 10, how much of it has been watched - and those words do come from `strings/`.
///
/// Internal rather than private for the same reason as `RankedTileCard`.
struct TileCard: View {
    let pictures: Pictures
    let tile: Tile
    let rank: Int?
    let words: [String: String]
    var says: String = ""
    /// Corners left to whatever holds the tile.
    var square = false
    let open: () -> Void
    @Environment(\.tileBox) private var box

    var body: some View {
        Button(action: open) {
            Art(pictures, images: tile.images, box: box, kind: .tall)
                .frame(width: box.width, height: box.height)
                .overlay(alignment: .topLeading) { if rank != nil { TopTen(words: words["badge.top_10"] ?? "") } }
                .overlay(alignment: .bottom) {
                    if tile.badges.contains(where: { $0.kind == .new }) { NewMark(words: words["badge.new"] ?? "") }
                }
                .background(Plate)
                .clipShape(RoundedRectangle(cornerRadius: square ? 0 : Corner.card))
        }
        .buttonStyle(Pressed())
        .says(says.isEmpty ? tile.name : says)
    }
}

/// The mark of a title in today's Top 10: a small plate in the tile's top corner, its words over
/// one another (reference: at the start's top corner).
struct TopTen: View {
    let words: String

    var body: some View {
        VStack(spacing: -1) {
            ForEach(Array(words.split(separator: " ").enumerated()), id: \.offset) { at, word in
                Text(word).brand(capped(at == 0 ? 9 : 13), 800).foregroundStyle(.white).lineLimit(1)
            }
        }
        .padding(.horizontal, 5)
        .padding(.vertical, 4)
        .background(Accent, in: UnevenRoundedRectangle(bottomTrailingRadius: 6))
        .fixedSize()
        .opacity(words.isEmpty ? 0 : 1)
    }
}

/// The mark of a title that is new: words on a plate in the middle of the tile's foot.
struct NewMark: View {
    let words: String

    var body: some View {
        Text(words)
            .brand(capped(11), 700)
            .foregroundStyle(.white)
            .lineLimit(1)
            .padding(.horizontal, 8)
            .frame(height: 18)
            .background(Accent, in: UnevenRoundedRectangle(topLeadingRadius: 4, topTrailingRadius: 4))
            .opacity(words.isEmpty ? 0 : 1)
    }
}
