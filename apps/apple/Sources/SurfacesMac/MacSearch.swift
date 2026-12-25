import Contract
import Ports
import SurfacesShared
import SwiftUI

struct MacSearchView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var query = ""
    @State private var results: [Tile] = []
    @State private var searching = false
    @State private var task: Task<Void, Never>?

    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 20) {
            HStack(spacing: 10) {
                Icon("icon_search", 18, tint: Muted)
                TextField(macFallbackWord(seen, "search.placeholder", "Search films and series…"), text: $query)
                    .textFieldStyle(.plain)
                    .font(BrandFont.of(16, 500))
                    .foregroundStyle(.white)
                    .onChange(of: query) { _, next in scheduleSearch(next) }
                if !query.isEmpty {
                    Button { query = ""; results = [] } label: {
                        Text(macFallbackWord(seen, "common.clear", "Clear")).brand(12, 600).foregroundStyle(Muted)
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(14)
            .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))

            if searching {
                ProgressView().tint(.white).frame(maxWidth: .infinity, minHeight: 160)
            } else if query.isEmpty {
                Text(macFallbackWord(seen, "search.prompt", "Type a title to search."))
                    .brand(15, 500)
                    .foregroundStyle(Muted)
                    .frame(maxWidth: .infinity, minHeight: 160)
            } else if results.isEmpty {
                Text(macFallbackWord(seen, "search.empty", "No matching titles."))
                    .brand(15, 500)
                    .foregroundStyle(Muted)
                    .frame(maxWidth: .infinity, minHeight: 160)
            } else {
                ScrollView {
                    let cols = [GridItem(.adaptive(minimum: 180, maximum: 240), spacing: 16)]
                    LazyVGrid(columns: cols, spacing: 16) {
                        ForEach(results, id: \.title.rawValue) { tile in
                            Button {
                                shell.go(Address.title + macTitlePath(tile.title))
                            } label: {
                                VStack(alignment: .leading, spacing: 6) {
                                    RoundedRectangle(cornerRadius: Corner.card)
                                        .fill(Plate)
                                        .frame(height: 112)
                                        .overlay {
                                            if let url = wide(tile.images) ?? tall(tile.images) {
                                                Art(shell.pictures, url, box: CGSize(width: 220, height: 112))
                                            }
                                        }
                                        .clipShape(RoundedRectangle(cornerRadius: Corner.card))
                                    Text(tile.name).brand(13, 600).foregroundStyle(.white).lineLimit(1)
                                }
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
            }
            Spacer(minLength: 0)
        }
        .padding(28)
    }

    private func scheduleSearch(_ text: String) {
        task?.cancel()
        let trimmed = text.trimmingCharacters(in: .whitespaces)
        guard !trimmed.isEmpty else { results = []; searching = false; return }
        task = Task {
            try? await Task.sleep(nanoseconds: 250_000_000)
            guard !Task.isCancelled else { return }
            searching = true
            let encoded = trimmed.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? trimmed
            if let raw = await shell.read("/v1/search?q=\(encoded)"),
               let page = try? JSONDecoder().decode(Screen.self, from: Data(raw.utf8)) {
                results = page.sections.flatMap { $0.tiles ?? [] }
            }
            searching = false
        }
    }
}
