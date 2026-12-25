import Contract
import Ports
import SurfacesShared
import SwiftUI

struct HelpView: View {
    let shell: Shell
    let seen: Seen

    var body: some View {
        GeometryReader { proxy in
            let edge = pageEdge(proxy.size.width)
            VStack(spacing: 0) {
                HStack(spacing: 12) {
                    Button { shell.back() } label: {
                        Icon("icon_back", 22, tint: .white)
                            .frame(width: 44, height: 44)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .says(seen.say("player.back"))

                    Text(seen.say("door.help"))
                        .brand(20, 700)
                        .foregroundStyle(.white)
                        .accessibilityAddTraits(.isHeader)

                    Spacer()
                }
                .padding(.horizontal, 12)
                .frame(height: 56)
                .background(Back.opacity(0.95))

                ScrollView {
                    VStack(alignment: .leading, spacing: 16) {
                        helpCard(title: seen.brand, body: seen.server)
                        if !seen.say("help.playback").isEmpty {
                            helpCard(title: seen.say("settings.playback"), body: seen.say("help.playback"))
                        }
                        if !seen.say("help.profiles").isEmpty {
                            helpCard(title: seen.say("profiles.choose.phone"), body: seen.say("help.profiles"))
                        }
                    }
                    .padding(.horizontal, edge)
                    .padding(.vertical, 20)
                }
            }
            .background(Back.ignoresSafeArea())
        }
    }

    private func helpCard(title: String, body: String) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title).brand(16, 700).foregroundStyle(.white)
            if !body.isEmpty {
                Text(body).brand(14, 400).foregroundStyle(Muted)
            }
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Plate, in: RoundedRectangle(cornerRadius: Corner.panel))
    }
}
