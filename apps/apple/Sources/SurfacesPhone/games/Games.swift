import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The games page. What stands on it comes from the service: a notice for each game that can be
/// opened, or rows once games have pictures of their own. While it sends nothing the page says so.
struct Games: View {
    let shell: Shell
    let seen: Seen

    @Environment(\.openURL) private var openURL

    var body: some View {
        let words = seen.words
        let screen = seen.screen?.name == .games ? seen.screen : nil
        let sections = screen?.sections ?? []
        let name = seen.nav.first(where: { $0.screen == .games })?.label ?? words["nav.games"] ?? ""

        GeometryReader { page in
            VStack(spacing: 0) {
                TopBar(
                    server: seen.server, name: name, back: { shell.back() },
                    bell: { shell.go(Address.notifications) }, unreadCount: seen.unreadNotifications, words: words
                )
                if sections.isEmpty {
                    Problem(title: words["games.soon"] ?? "", art: .games)
                } else {
                    ScrollView {
                        VStack(spacing: 12) {
                            ForEach(sections, id: \.id) { section in
                                if section.hasNotice {
                                    game(section.notice)
                                } else if rowKinds.contains(section.kind) {
                                    SectionRow(pictures: shell.pictures, section: section, words: words, open: { shell.go(titleAddress($0.title)) })
                                }
                            }
                            Color.clear.frame(height: barRoom)
                        }
                        .padding(.top, 10)
                        .frame(maxWidth: 720)
                        .frame(maxWidth: .infinity)
                    }
                }
            }
            .environment(\.tileBox, tileBox(page.size.width))
        }
    }

    private func game(_ notice: Notice) -> some View {
        Button {
            if let address = URL(string: seen.server + notice.actionAddress) { openURL(address) }
        } label: {
            HStack(spacing: 14) {
                ShelfArt(.games, size: 64)
                VStack(alignment: .leading, spacing: 4) {
                    Text(notice.label).brand(18, 700).foregroundStyle(.white)
                    if !notice.text.isEmpty { Text(notice.text).brand(15, 400).foregroundStyle(quietInk) }
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: 8)
                if !notice.actionLabel.isEmpty {
                    Text(notice.actionLabel)
                        .brand(15, 700)
                        .foregroundStyle(Back)
                        .padding(.horizontal, 16)
                        .frame(height: grown(38))
                        .background(.white, in: RoundedRectangle(cornerRadius: min(Corner.button, 19)))
                }
            }
            .padding(14)
            .background(Plate, in: RoundedRectangle(cornerRadius: Corner.panel))
            .overlay(RoundedRectangle(cornerRadius: Corner.panel).strokeBorder(hairline, lineWidth: 1))
        }
        .buttonStyle(Pressed())
        .saysItsWords()
        .padding(.horizontal, 12)
    }
}
