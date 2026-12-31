import Contract
import Ports
import SurfacesShared
import SwiftUI

/// One title in a row, as one thing to look at.
struct TileCard: SwiftUI.View {
    let pictures: Pictures
    let tile: Tile
    let words: [String: String]
    let page: Page
    var ranked = false
    let open: (TitleKey) -> Void

    var body: some SwiftUI.View {
        Button { open(tile.title) } label: {
            if ranked {
                RankedCard(pictures: pictures, tile: tile, words: words, page: page)
            } else {
                WideCard(pictures: pictures, tile: tile, words: words, box: page.tile)
            }
        }
        .buttonStyle(.plain)
        .reachable(says: tileWords(tile, words), corner: Round.card)
    }
}

struct Row: SwiftUI.View {
    let pictures: Pictures
    let section: Contract.Section
    let words: [String: String]
    let page: Page
    let open: (TitleKey) -> Void

    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: titleGap) {
            RowTitle(section.title, page)
            ScrollView(.horizontal) {
                LazyHStack(alignment: .top, spacing: gutter) {
                    ForEach(Array(section.tiles.enumerated()), id: \.offset) { _, tile in
                        TileCard(
                            pictures: pictures, tile: tile, words: words, page: page,
                            ranked: section.kind == .ranked, open: open
                        )
                    }
                }
                .scrollTargetLayout()
                .padding(.horizontal, page.edge)
            }
            .scrollTargetBehavior(.viewAligned)
            .scrollIndicators(.hidden)
            .scrollClipDisabled()
        }
    }
}

struct RowTitle: SwiftUI.View {
    let text: String
    let page: Page

    init(_ text: String, _ page: Page) {
        self.text = text
        self.page = page
    }

    var body: some SwiftUI.View {
        if !text.isEmpty {
            Text(text)
                .brand(page.of(32), 700)
                .foregroundStyle(Ink)
                .accessibilityAddTraits(.isHeader)
                .padding(.horizontal, page.edge)
        }
    }
}

/// Every title of a section at once, in columns that line up with the rows.
struct TileGrid: SwiftUI.View {
    let pictures: Pictures
    let tiles: [Tile]
    let words: [String: String]
    let page: Page
    let open: (TitleKey) -> Void

    var body: some SwiftUI.View {
        LazyVGrid(
            columns: Array(repeating: GridItem(.fixed(page.tile.width), spacing: gutter), count: page.across),
            alignment: .leading, spacing: gutter
        ) {
            ForEach(Array(tiles.enumerated()), id: \.offset) { _, tile in
                TileCard(pictures: pictures, tile: tile, words: words, page: page, open: open)
            }
        }
        .padding(.horizontal, page.edge)
    }
}
