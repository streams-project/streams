import Contract
import Ports
import SwiftUI

struct DoorView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    var body: some SwiftUI.View {
        let words = seen.words
        VStack(spacing: 28) {
            Spacer()
            Mark(96)
            Text(seen.brand)
                .brand(34, 800)
                .foregroundStyle(Ink)
            HStack(spacing: 20) {
                Button { shell.go(Address.sign_in) } label: {
                    WordButton(word: words["door.sign_in"] ?? "", icon: "icon_user", dark: true)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)

                if !seen.accountsRequired {
                    Button { shell.go(Address.home) } label: {
                        WordButton(word: words["nav.home"] ?? "", icon: "icon_home", dark: false)
                    }
                    .buttonStyle(.plain)
                    .reachable(corner: Round.field)
                }
            }
            Spacer()
        }
        .padding(40)
        .plate(Round.panel)
        .forward(Depth.panel)
    }
}

struct SignInView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var email = ""
    @State private var password = ""

    var body: some SwiftUI.View {
        let words = seen.words
        VStack(alignment: .leading, spacing: 18) {
            Text(words["door.sign_in"] ?? "")
                .brand(28, 700)
                .foregroundStyle(Ink)
                .accessibilityAddTraits(.isHeader)

            TextField("", text: $email, prompt: Text(words["signin.email"] ?? ""))
                .padding(16)
                .plate(Round.field)
                .accessibilityLabel(words["signin.email"] ?? "")

            SecureField("", text: $password, prompt: Text(words["signin.password"] ?? ""))
                .padding(16)
                .plate(Round.field)
                .accessibilityLabel(words["signin.password"] ?? "")

            if let notice = seen.notice, !notice.isEmpty {
                Text(notice).brand(15, 500).foregroundStyle(Join)
            }

            HStack(spacing: 16) {
                Button { shell.back() } label: {
                    WordButton(word: words["player.back"] ?? "", icon: "icon_back", dark: false)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)

                Button {
                    shell.act(.signIn(ActionSignIn(email: email, password: password)))
                } label: {
                    WordButton(word: words["door.sign_in"] ?? "", icon: "icon_check", dark: true)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)
            }
        }
        .padding(32)
        .frame(maxWidth: 520)
        .plate(Round.panel)
        .forward(Depth.panel)
    }
}

struct ProfileGateView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    var body: some SwiftUI.View {
        let words = seen.words
        VStack(spacing: 28) {
            Text(words["profiles.choose.phone"] ?? "")
                .brand(28, 700)
                .foregroundStyle(Ink)
                .accessibilityAddTraits(.isHeader)

            let cols = [GridItem(.adaptive(minimum: 120, maximum: 160), spacing: 24)]
            LazyVGrid(columns: cols, spacing: 24) {
                ForEach(seen.profiles, id: \.id) { profile in
                    Button {
                        shell.act(.enterProfile(ActionEnterProfile(profile: profile.id)))
                    } label: {
                        VStack(spacing: 10) {
                            ZStack {
                                RoundedRectangle(cornerRadius: Round.card)
                                    .fill(profile.kids ? Join : Accent)
                                    .frame(width: 96, height: 96)
                                Text(String(profile.name.prefix(1)).uppercased())
                                    .brand(34, 800)
                                    .foregroundStyle(.white)
                                if let avatar = profile.avatar, !avatar.isEmpty {
                                    Art(shell.pictures, avatar, box: CGSize(width: 96, height: 96))
                                        .frame(width: 96, height: 96)
                                        .clipShape(RoundedRectangle(cornerRadius: Round.card))
                                }
                            }
                            Text(profile.name)
                                .brand(15, 700)
                                .foregroundStyle(Ink)
                                .lineLimit(1)
                        }
                        .padding(10)
                    }
                    .buttonStyle(.plain)
                    .reachable(says: profile.name, corner: Round.card)
                }
            }
            .frame(maxWidth: 720)
        }
        .padding(32)
    }
}

struct SearchView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var query = ""
    @State private var results: [Tile] = []

    var body: some SwiftUI.View {
        let words = seen.words
        VStack(alignment: .leading, spacing: 20) {
            HStack(spacing: 16) {
                Button { shell.back() } label: {
                    WordButton(word: words["player.back"] ?? "", icon: "icon_back", dark: false)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)

                TextField("", text: $query, prompt: Text(words["search.placeholder"] ?? ""))
                    .padding(16)
                    .plate(Round.field)
                    .onSubmit { Task { await search() } }

                Button { Task { await search() } } label: {
                    WordButton(word: words["nav.search"] ?? "", icon: "icon_search", dark: true)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)
            }

            if results.isEmpty {
                Text(words["search.prompt"] ?? "")
                    .brand(16, 500)
                    .foregroundStyle(InkSoft)
                    .frame(maxWidth: .infinity, minHeight: 160)
            } else {
                ScrollView {
                    let cols = [GridItem(.adaptive(minimum: 200, maximum: 280), spacing: 20)]
                    LazyVGrid(columns: cols, spacing: 20) {
                        ForEach(results, id: \.title.rawValue) { tile in
                            Button {
                                shell.go(Address.title + tile.title.rawValue.replacingOccurrences(of: ":", with: "/"))
                            } label: {
                                VStack(alignment: .leading, spacing: 8) {
                                    Art(shell.pictures, wide(tile.images) ?? tall(tile.images), box: CGSize(width: 240, height: 135))
                                        .frame(height: 135)
                                        .clipShape(RoundedRectangle(cornerRadius: Round.card))
                                    Text(tile.name).brand(15, 700).foregroundStyle(Ink).lineLimit(1)
                                }
                                .padding(8)
                            }
                            .buttonStyle(.plain)
                            .reachable(says: tile.name, corner: Round.card)
                        }
                    }
                }
            }
            Spacer(minLength: 0)
        }
        .padding(28)
    }

    private func search() async {
        let trimmed = query.trimmingCharacters(in: .whitespaces)
        guard !trimmed.isEmpty else { results = []; return }
        let encoded = trimmed.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? trimmed
        if let raw = await shell.read("/v1/search?q=\(encoded)"),
           let page = try? JSONDecoder().decode(Screen.self, from: Data(raw.utf8)) {
            results = page.sections.flatMap { $0.tiles ?? [] }
        }
    }
}

struct NotificationsView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    var body: some SwiftUI.View {
        let words = seen.words
        let items = seen.screen?.sections.flatMap { $0.tiles ?? [] } ?? []
        VStack(alignment: .leading, spacing: 20) {
            HStack(spacing: 16) {
                Button { shell.back() } label: {
                    WordButton(word: words["player.back"] ?? "", icon: "icon_back", dark: false)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)

                Text(words["nav.notifications"] ?? "")
                    .brand(26, 700)
                    .foregroundStyle(Ink)
                    .accessibilityAddTraits(.isHeader)
            }

            if items.isEmpty {
                Text(words["notifications.empty"] ?? "")
                    .brand(16, 500)
                    .foregroundStyle(InkSoft)
                    .frame(maxWidth: .infinity, minHeight: 160)
            } else {
                ScrollView {
                    VStack(spacing: 14) {
                        ForEach(items, id: \.title.rawValue) { tile in
                            Button {
                                shell.go(Address.title + tile.title.rawValue.replacingOccurrences(of: ":", with: "/"))
                            } label: {
                                HStack(spacing: 16) {
                                    Art(shell.pictures, wide(tile.images) ?? tall(tile.images), box: CGSize(width: 120, height: 68))
                                        .frame(width: 120, height: 68)
                                        .clipShape(RoundedRectangle(cornerRadius: Round.card))
                                    Text(tile.name).brand(16, 700).foregroundStyle(Ink)
                                    Spacer()
                                }
                                .padding(12)
                                .plate(Round.card)
                            }
                            .buttonStyle(.plain)
                            .reachable(says: tile.name, corner: Round.card)
                        }
                    }
                }
            }
            Spacer(minLength: 0)
        }
        .padding(28)
    }
}

struct SettingsView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    var body: some SwiftUI.View {
        let words = seen.words
        VStack(alignment: .leading, spacing: 20) {
            HStack(spacing: 16) {
                Button { shell.back() } label: {
                    WordButton(word: words["player.back"] ?? "", icon: "icon_back", dark: false)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)

                Text(words["settings.title"] ?? "")
                    .brand(26, 700)
                    .foregroundStyle(Ink)
                    .accessibilityAddTraits(.isHeader)
            }

            VStack(alignment: .leading, spacing: 14) {
                Button { shell.go(Address.profiles) } label: {
                    WordButton(word: words["profiles.choose.phone"] ?? "", icon: "icon_user", dark: false)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)

                Button { shell.act(.signOut(ActionSignOut(everywhere: false))) } label: {
                    WordButton(word: words["settings.sign_out"] ?? "", icon: "icon_leave", dark: true)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)
            }
            .padding(24)
            .plate(Round.panel)
            .forward(Depth.panel)

            Spacer(minLength: 0)
        }
        .padding(28)
    }
}
