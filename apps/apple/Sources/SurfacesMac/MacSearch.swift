import Contract
import Ports
import SurfacesShared
import SwiftUI

struct MacSearchView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var query = ""
    @State private var suggestions: [String] = []
    @State private var results: [Tile] = []
    @State private var searching = false
    @State private var failed = false
    @State private var task: Task<Void, Never>?

    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 18) {
            HStack(spacing: 10) {
                Icon("icon_search", 18, tint: Muted)
                TextField(macFallbackWord(seen, "nav.search", "Search"), text: $query)
                    .textFieldStyle(.plain)
                    .font(BrandFont.of(16, 500))
                    .foregroundStyle(.white)
                    .onChange(of: query) { _, next in scheduleSearch(next) }
                    .onSubmit { Task { await runSearch(query) } }
                if !query.isEmpty {
                    Button {
                        query = ""
                        suggestions = []
                        results = []
                        failed = false
                    } label: {
                        Text(macFallbackWord(seen, "common.cancel", "Clear")).brand(12, 600).foregroundStyle(Muted)
                    }
                    .buttonStyle(.plain)
                    .keyboardShortcut(.escape, modifiers: [])
                }
            }
            .padding(14)
            .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: Corner.field, style: .continuous).stroke(Color.white.opacity(0.10), lineWidth: 1))

            if !suggestions.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        ForEach(suggestions, id: \.self) { term in
                            Button {
                                query = term
                                Task { await runSearch(term) }
                            } label: {
                                Text(term)
                                    .brand(13, 600)
                                    .foregroundStyle(.white)
                                    .padding(.horizontal, 14)
                                    .frame(height: 32)
                                    .background(Plate, in: RoundedRectangle(cornerRadius: Corner.chipEnd, style: .continuous))
                                    .overlay(RoundedRectangle(cornerRadius: Corner.chipEnd, style: .continuous).stroke(Color.white.opacity(0.1), lineWidth: 1))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
            }

            if searching {
                ProgressView().tint(.white).frame(maxWidth: .infinity, minHeight: 160)
            } else if failed {
                VStack(spacing: 12) {
                    Text(macFallbackWord(seen, "error.no_server", "Search failed.")).brand(15, 500).foregroundStyle(Muted)
                    Button { Task { await runSearch(query) } } label: {
                        Text(macFallbackWord(seen, "error.try_again", "Try again"))
                            .brand(14, 700)
                            .foregroundStyle(Back)
                            .padding(.horizontal, 18)
                            .frame(height: 36)
                            .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button, style: .continuous))
                    }
                    .buttonStyle(.plain)
                }
                .frame(maxWidth: .infinity, minHeight: 160)
            } else if query.isEmpty {
                Text(macFallbackWord(seen, "search.recommended", "Search films and series"))
                    .brand(15, 500)
                    .foregroundStyle(Muted)
                    .frame(maxWidth: .infinity, minHeight: 160)
            } else if results.isEmpty {
                Text(macFallbackWord(seen, "error.not_found", "No matching titles."))
                    .brand(15, 500)
                    .foregroundStyle(Muted)
                    .frame(maxWidth: .infinity, minHeight: 160)
            } else {
                ScrollView {
                    let cols = [GridItem(.adaptive(minimum: 180, maximum: 240), spacing: 16)]
                    LazyVGrid(columns: cols, spacing: 16) {
                        ForEach(results, id: \.title.rawValue) { tile in
                            Button {
                                shell.go(macTitleAddress(tile.title))
                            } label: {
                                VStack(alignment: .leading, spacing: 6) {
                                    ZStack {
                                        RoundedRectangle(cornerRadius: Corner.card)
                                            .fill(Plate)
                                        Text(String(tile.name.prefix(2)).uppercased())
                                            .brand(22, 800)
                                            .foregroundStyle(Muted.opacity(0.5))
                                        if let url = wide(tile.images) ?? tall(tile.images) {
                                            Art(shell.pictures, url, box: CGSize(width: 240, height: 135))
                                                .frame(maxWidth: .infinity, maxHeight: .infinity)
                                        }
                                    }
                                    .aspectRatio(16 / 9, contentMode: .fit)
                                    .clipShape(RoundedRectangle(cornerRadius: Corner.card))
                                    Text(tile.name).brand(13, 600).foregroundStyle(.white).lineLimit(1)
                                }
                            }
                            .buttonStyle(.plain)
                            .says(tile.name)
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
        guard !trimmed.isEmpty else {
            suggestions = []
            results = []
            searching = false
            failed = false
            return
        }
        task = Task {
            try? await Task.sleep(nanoseconds: 250_000_000)
            guard !Task.isCancelled else { return }
            await runSearch(trimmed)
        }
    }

    private func runSearch(_ text: String) async {
        let trimmed = text.trimmingCharacters(in: .whitespaces)
        guard !trimmed.isEmpty else { return }
        searching = true
        failed = false
        let encoded = trimmed.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? trimmed
        async let suggestReq = shell.read("/v1/search/suggest?q=\(encoded)")
        async let searchReq = shell.read("/v1/search?q=\(encoded)")
        let (suggestRaw, searchRaw) = await (suggestReq, searchReq)
        if let suggestRaw, let parsed = try? Suggestions(serializedBytes: suggestRaw) {
            suggestions = parsed.items
        }
        if let searchRaw, let page = try? Screen(serializedBytes: searchRaw) {
            results = page.sections.flatMap(\.tiles)
        } else {
            failed = searchRaw == nil
        }
        searching = false
    }
}
