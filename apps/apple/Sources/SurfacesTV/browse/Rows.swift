import Contract
import CoreText
import Ports
import SwiftUI

private let step: CGFloat = 328
private let ahead = 5
private let nextPosters = 6
private let posterBox = CGSize(width: 311, height: 504)
private let slide = 0.24
private let fade = 0.2

/// The open card, and the gutter between it and the poster beside it.
let openWide: CGFloat = 904
let openHigh: CGFloat = 508

/// How much smaller the open card is than the hero: one ratio, taken on the width, so a box scaled
/// by it keeps its shape. 904 / 1776 = 0.509.
let openMarkScale = openWide / heroWide

/// The box the title's own treatment is fitted into on the open card: the hero's box at that ratio.
/// Kept as the scale gives it rather than rounded to whole pixels, because rounding each side
/// separately changes the shape of the box the treatment is fitted into, which is the whole point of
/// scaling it in one ratio. An earlier pair, 305 x 102, was 3:1 by hand and 2.99:1 in fact.
let openMarkWide = heroMark.width * openMarkScale
let openMarkHigh = heroMark.height * openMarkScale
private let gutter: CGFloat = 17

/// A ranked row keeps the same tile and widens the gutter, so each rank numeral has its own room:
/// pitch 457 instead of 328, and the row starts further in to leave the first numeral its place.
/// (`notes/netflix-reference/tv/00-netflix-on-the-tv-measured.md` section 6b: "Top 10 rows keep the
/// same 311 px tile and widen the gutter to 146 px (pitch 457)". The lead 199 and the pitch were
/// re-measured off `04-top10-row-1920x1080.jpg`: the focused card's outline runs x 194-1100, the
/// next poster's left edge is 1249 and the one after it 1706.)
private let rankedStep: CGFloat = 457
private let rankedLead: CGFloat = 199
/// The widened gutter, which is also the box each numeral is drawn in.
private let rankedGutter: CGFloat = 146

/// The numeral, off `04-top10-row-1920x1080.jpg`: the "3" ink is 111 x 219 with a 4-5 px stroke, its
/// right edge stands 9 px before the tile it counts, and its ink starts at y 204 in a band whose
/// tiles start at 199. The 8 is that 9 px gap, and it is used for the first numeral in the row as
/// well, where the reference leaves 22 px before the focused card: one gap everywhere, so the
/// numeral does not slide sideways as focus arrives. Deliberate, and not measured.
private let rankHigh: CGFloat = 219
private let rankGap: CGFloat = 8
private let rankLine: CGFloat = 5
private let rankBand: CGFloat = 199
private let rankTop: CGFloat = 204

/// All the room a numeral is given: from the screen's edge to the right edge of the first numeral in
/// the row, which is the tightest place any numeral in that row can sit. Every numeral in every
/// ranked row is held to this one figure, so a numeral does not change size, and its ink does not
/// move, when focus walks onto the tile beside it.
///
/// Measured through this same Core Text path on `inter.ttf`: one figure is drawn 85 to 148 pt wide
/// and the full 219 tall whatever room it is given, and "10" comes out 191 x 154 in this room. The
/// brand's figures are wider than the gutter they stand in, so "10" leans 45 pt back behind the
/// poster before it; given the whole screen instead it would be 272 x 219, which is why a numeral
/// used to grow and shrink as focus walked along a Top 10 row.
private let rankRoom: CGFloat = rankedLead - rankGap

/// The curve every move on this page uses.
public func glide(_ seconds: Double) -> Animation {
    .timingCurve(0.22, 0.61, 0.2, 1, duration: seconds)
}

private let cardFoot = LinearGradient(colors: [.clear, .black.opacity(0.7)], startPoint: .top, endPoint: .bottom)

/// One poster in a row. It draws a picture and sometimes a badge over it, and no words of its own:
/// the title's name is the poster, it comes from the answer, and it needs no key. The badges drawn
/// on top say the rest themselves, inside the same node.
struct Poster: View {
    let pictures: Pictures
    let tile: Tile
    let words: [String: String]
    var ranked = false

    var body: some View {
        ZStack(alignment: .bottomLeading) {
            Raised
            Art(pictures, images: tile.images, box: posterBox, kind: .tall)
            TileBadges(ranked ? withoutRankBadge(tile) : tile, words).padding(12.ref)
            if tile.hasPercent && tile.percent > 0 { WatchedBar(percent: tile.percent) }
        }
        .frame(width: 311.ref, height: 504.ref)
        .clipShape(shapeOf(Round.card))
        .says(tileName(tile, words, ranked: ranked))
    }
}

/// The card stays still and its art crossfades.
private struct OpenCard: View {
    let pictures: Pictures
    let tile: Tile
    let words: [String: String]
    /// The title's own treatment, when the catalogue has one for it.
    let mark: String?
    let lead: CGFloat
    let ranked: Bool
    let focused: Bool
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let shape = shapeOf(Round.card)
        ZStack(alignment: .bottomLeading) {
            Raised
            Art(pictures, images: tile.images, box: CGSize(width: openWide, height: openHigh),
                fallbackBox: posterBox, fallbackKind: .tall)
                .id(tile.title)
                .transition(reduceMotion ? .identity : .opacity.animation(.linear(duration: slide)))
            cardFoot.frame(height: 200.ref)
            // The reference carries the title's own treatment on the still and never a line of text
            // over it (frames 03 and 04: a composited treatment bottom left, no set text). The name
            // is what is left when the catalogue has no treatment for this title.
            //
            // No measurement sets a size for the treatment on the focused still, so the box is this
            // app's own hero box scaled down in one ratio both ways (`openMarkWide`). An earlier 132
            // scaled the height by the height ratio instead, which stretched the box.
            if let mark {
                // The card itself is given the title's name, so the treatment inside it would be a
                // second reading of the same words.
                Logo(pictures: pictures, url: mark, width: openMarkWide, height: openMarkHigh)
                    .padding(.leading, 24.ref)
                    .padding(.bottom, 24.ref)
            } else {
                Text(tile.name)
                    .brand(44, 800)
                    .foregroundStyle(.white)
                    .lineLimit(1)
                    .frame(width: 856.ref, alignment: .leading)
                    .padding(.leading, 24.ref)
                    .padding(.bottom, 16.ref)
            }
        }
        .frame(width: openWide.ref, height: openHigh.ref)
        // A badge sits on the other corner from the treatment.
        .overlay(alignment: .bottomTrailing) {
            TileBadges(ranked ? withoutRankBadge(tile) : tile, words)
                .padding(.trailing, 24.ref).padding(.bottom, 24.ref)
        }
        .overlay(alignment: .bottom) {
            if tile.hasPercent && tile.percent > 0 { WatchedBar(percent: tile.percent) }
        }
        .clipShape(shape)
        .overlay(shape.stroke(.white, lineWidth: focused ? 3.ref : 0))
        // Its treatment is a picture of the title's name, and when the catalogue has none the name
        // is drawn as text instead; either way the words are the title's, from the answer.
        .says(tileName(tile, words, ranked: ranked), on: focused)
        .offset(x: lead.ref, y: 200.ref)
    }
}

/// The rank supplied by the catalogue for this tile.
func rankOf(_ tile: Tile) -> Int? {
    tile.badges.first(where: { $0.kind == .ranked && $0.hasRank && $0.rank > 0 }).map { Int($0.rank) }
}

func tileName(_ tile: Tile, _ words: [String: String], ranked: Bool) -> String {
    let rank = ranked ? rankOf(tile).flatMap { words["badge.ranked"]?.fill("rank", $0) } : nil
    let progress = tile.hasPercent && tile.percent > 0 ? words["say.watched_percent"]?.fill("percent", tile.percent) : nil
    return sayBoth(sayBoth(rank, tile.name), progress)
}

struct WatchedBar: View {
    let percent: UInt32

    var body: some View {
        GeometryReader { space in
            Rectangle()
                .fill(Accent)
                .frame(width: space.size.width * CGFloat(min(percent, 100)) / 100)
        }
        .frame(height: 8.ref)
        .background(Color.white.opacity(0.3))
        .accessibilityHidden(true)
    }
}

/// The same tile without the rank badge, for a row that draws the rank as a numeral instead.
private func withoutRankBadge(_ tile: Tile) -> Tile {
    var plain = tile
    plain.badges = (tile.badges ?? []).filter { $0.kind != .ranked }
    return plain
}

/// What is drawn for a place: the same figures in every language. What a tile says of its place is in
/// the language's own digits.
func rankFigures(_ rank: Int) -> String { String(rank) }

/// A rank numeral, an outline with no fill, standing in the gutter before the tile it counts.
/// It is drawn under the tiles, so a number too wide for the gutter tucks behind the one before.
private struct RankMark: View {
    let rank: Int

    var body: some View {
        // Asking for the brand's text while the view is built, where every other caller asks, puts
        // its letters in the hands of the process by name before the shape asks Core Text for them.
        _ = BrandFont.of(10, 700)
        return RankShape(text: rankFigures(rank))
            .stroke(.white.opacity(0.5), lineWidth: rankLine.ref)
            .frame(width: rankedGutter.ref, height: rankHigh.ref)
            // The numeral is an outline of a figure drawn in the gutter beside the tile it counts.
            // The place is part of what the tile says, through its ranked badge, so the numeral
            // itself is decoration rather than a second reading of the same number.
            .decoration()
    }
}

/// The brand's own figures as one path, its ink as tall as the box and its right edge on the box's
/// right. A figure wider than the box hangs off its left.
private struct RankShape: Shape {
    let text: String

    func path(in rect: CGRect) -> Path {
        let font = CTFontCreateWithName("Inter-Regular" as CFString, 100, nil)
        var letters = Array(text.utf16)
        var glyphs = [CGGlyph](repeating: 0, count: letters.count)
        guard !letters.isEmpty,
              CTFontGetGlyphsForCharacters(font, &letters, &glyphs, letters.count) else { return Path() }
        var steps = [CGSize](repeating: .zero, count: glyphs.count)
        CTFontGetAdvancesForGlyphs(font, .horizontal, &glyphs, &steps, glyphs.count)
        let whole = CGMutablePath()
        var x: CGFloat = 0
        for (index, glyph) in glyphs.enumerated() {
            if let drawn = CTFontCreatePathForGlyph(font, glyph, nil) {
                whole.addPath(drawn, transform: CGAffineTransform(translationX: x, y: 0))
            }
            x += steps[index].width
        }
        let ink = whole.boundingBox
        guard ink.width > 0, ink.height > 0 else { return Path() }
        // Letters are built upwards, so the turn flips them as it sizes them; the outline is drawn
        // along the line, half of it outside, and the box holds all of it.
        let grow = min((rect.height - rankLine) / ink.height, (rankRoom - rankLine) / ink.width)
        var turn = CGAffineTransform(scaleX: grow, y: -grow)
        let sized = ink.applying(turn)
        turn = turn.concatenating(CGAffineTransform(
            translationX: rect.maxX - rankLine / 2 - sized.maxX,
            y: rect.minY + rankLine / 2 - sized.minY
        ))
        guard let turned = whole.copy(using: &turn) else { return Path() }
        return Path(turned)
    }
}

/// The row that owns the screen: its focused title opens wide with the next ones beside it.
struct OpenRow: View {
    let shell: Shell
    let words: [String: String]
    let store: DetailStore
    let section: Contract.Section
    let at: Int
    var focused = true
    @State private var detail: TitleDetail?
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let tiles = section.tiles ?? []
        let at = min(at, tiles.count - 1)
        let tile = tiles[at]
        // A ranked row counts its tiles in the gutter, so it keeps a wider pitch and starts further in.
        let ranked = section.kind == .ranked
        let lead = ranked ? rankedLead : pageEdge
        let pitch = ranked ? rankedStep : step
        let open = lead + openWide + (ranked ? rankedGutter : gutter)
        func placeOf(_ index: Int) -> CGFloat { open + CGFloat(index - 1 - at) * pitch }
        return ZStack(alignment: .topLeading) {
            Text(section.title ?? "").brand(32, 700).foregroundStyle(.white).offset(x: pageEdge.ref, y: 146.ref)
                .accessibilityAddTraits(.isHeader)
            if ranked {
                ForEach(at..<min(at + ahead + 1, tiles.count), id: \.self) { index in
                    let edge = index == at ? lead : placeOf(index)
                    if let rank = rankOf(tiles[index]) {
                        RankMark(rank: rank)
                            .offset(x: (edge - rankGap - rankedGutter).ref, y: rankTop.ref)
                    }
                }
            }
            if at > 0 {
                Poster(pictures: shell.pictures, tile: tiles[at - 1], words: words, ranked: ranked)
                    .opacity(0.55)
                    .offset(x: (lead - pitch - 8).ref, y: 202.ref)
            }
            // The poster under the card is drawn too, so a title leaving the card slides out from it.
            ForEach(at..<min(at + ahead + 1, tiles.count), id: \.self) { index in
                Poster(pictures: shell.pictures, tile: tiles[index], words: words, ranked: ranked)
                    .offset(x: placeOf(index).ref, y: 202.ref)
            }
            OpenCard(
                pictures: shell.pictures,
                tile: tile,
                words: words,
                mark: logo((tile.images ?? []) + (detail?.images ?? [])),
                lead: lead,
                ranked: ranked,
                focused: focused
            )
            VStack(alignment: .leading, spacing: 0) {
                if let detail { Facts(detail, words) }
            }
            .offset(x: lead.ref, y: 728.ref)
            Text(detail?.overview ?? "")
                .brand(30)
                .lines(30, 39)
                .foregroundStyle(.white.opacity(0.8))
                .lineLimit(3)
                .frame(width: 1000.ref, alignment: .leading)
                .offset(x: lead.ref, y: 768.ref)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .animation(reduceMotion ? nil : glide(slide), value: at)
        .task(id: tile.title) {
            if store.kept[tile.title] == nil { withAnimation(.linear(duration: fade)) { detail = nil } }
            let got = await detailOf(shell, store, tile.title)
            if !Task.isCancelled { withAnimation(.linear(duration: fade)) { detail = got } }
        }
    }
}

/// The next row, dim, cut by the screen's edge.
/// It shows where the viewer left it: the kept tile first, the one before it at the edge, as the open row does.
struct NextRow: View {
    let pictures: Pictures
    let section: Contract.Section
    let high: Bool
    let words: [String: String]
    var at: Int = 0

    var body: some View {
        let tiles = section.tiles ?? []
        let top: CGFloat = high ? 1001 : 998
        // A ranked row is one row with one geometry, drawn in two places: here and open above. It
        // keeps its wider pitch and its numerals here too, so the row does not re-space and swap its
        // rank badges for numerals the moment focus walks into it.
        let ranked = section.kind == .ranked
        let lead = ranked ? rankedLead : pageEdge
        let pitch = ranked ? rankedStep : step
        return ZStack(alignment: .topLeading) {
            Text(section.title ?? "").brand(32, 700).foregroundStyle(.white)
                .accessibilityAddTraits(.isHeader)
                .offset(x: pageEdge.ref, y: (high ? 946 : 944).ref)
            if ranked {
                ForEach(Array(tiles.dropFirst(at).prefix(nextPosters).enumerated()), id: \.offset) { index, tile in
                    if let rank = rankOf(tile) {
                        RankMark(rank: rank)
                            .offset(
                                x: (lead + CGFloat(index) * pitch - rankGap - rankedGutter).ref,
                                y: (top + rankTop - rankBand).ref
                            )
                    }
                }
            }
            if at > 0, let before = tiles[safe: at - 1] {
                Poster(pictures: pictures, tile: before, words: words, ranked: ranked)
                    .offset(x: (lead - pitch).ref, y: top.ref)
            }
            ForEach(Array(tiles.dropFirst(at).prefix(nextPosters).enumerated()), id: \.offset) { index, tile in
                Poster(pictures: pictures, tile: tile, words: words, ranked: ranked)
                    .offset(x: (lead + CGFloat(index) * pitch).ref, y: top.ref)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .opacity(0.5)
    }
}
