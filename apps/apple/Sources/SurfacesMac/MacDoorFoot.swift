import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The row at the foot of every page of the door: Help at one end, and the language of the page at the
/// other when there is more than one.
struct MacDoorFoot: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let margin: CGFloat
    @State private var languages: [Language] = []
    @State private var hovered = false

    var body: some SwiftUI.View {
        HStack(spacing: 24) {
            Button { shell.go(Address.help) } label: {
                Text(seen.say("door.help"))
                    .brand(14)
                    .foregroundStyle(hovered ? Color.white : Muted)
                    .frame(minWidth: 48, minHeight: 48, alignment: .leading)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .onHover { hovered = $0 }
            .saysItsWords()
            .accessibilityIdentifier("door.help")
            Spacer(minLength: 0)
            if languages.count > 1 { speaking }
        }
        .padding(.top, 1)
        .frame(height: MacEntrance.foot)
        .overlay(alignment: .top) { Color.white.opacity(0.09).frame(height: 1).accessibilityHidden(true) }
        .padding(.horizontal, margin)
        .task { languages = await shell.read("/v1/languages", as: LanguageList.self)?.languages ?? [] }
    }

    private var speaking: some SwiftUI.View {
        let now = languages.first { $0.code == seen.language }?.name ?? ""
        return Menu {
            ForEach(languages, id: \.code) { one in
                Toggle(one.name, isOn: Binding(
                    get: { one.code == seen.language },
                    set: { if $0 { shell.speak(one.code) } }
                ))
            }
        } label: {
            HStack(spacing: 6) {
                Text(now).brand(14).foregroundStyle(Muted).lineLimit(1)
                Icon("icon_caret_down", 24, tint: Muted)
            }
            .frame(height: 48)
            .contentShape(Rectangle())
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .menuIndicator(.hidden)
        .fixedSize()
        // The mark's own room goes past the end of the line, as it does on the website.
        .padding(.trailing, -2)
        .says("\(seen.say("help.language")), \(now)")
        .accessibilityIdentifier("door.language")
    }
}
