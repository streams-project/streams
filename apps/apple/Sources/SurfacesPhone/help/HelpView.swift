import Contract
import Ports
import SurfacesShared
import SwiftUI

struct HelpView: View {
    let shell: Shell
    let seen: Seen

    @State private var checking = false
    @State private var checkResult: String?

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
                    .says(seen.say("common.back"))

                    Text(seen.say("help.title"))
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
                        helpCard(title: seen.say("help.server"), body: seen.server)
                        if let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String {
                            helpCard(title: seen.say("help.app_version"), body: version)
                        }
                        networkCheckCard
                        Button { shell.go(Address.settings) } label: {
                            HStack {
                                Text(seen.say("settings.title")).brand(15, 700).foregroundStyle(.white)
                                Spacer()
                                Icon("icon_back", 16, tint: Muted).rotationEffect(.degrees(180))
                            }
                            .padding(16)
                            .background(Plate, in: RoundedRectangle(cornerRadius: Corner.panel))
                        }
                        .buttonStyle(.plain)
                        .saysItsWords()
                    }
                    .padding(.horizontal, edge)
                    .padding(.vertical, 20)
                }
            }
            .background(Back.ignoresSafeArea())
        }
    }

    private var networkCheckCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(seen.say("help.network")).brand(16, 700).foregroundStyle(.white)
            if !seen.say("help.check.hint").isEmpty {
                Text(seen.say("help.check.hint")).brand(14, 400).foregroundStyle(Muted)
            }
            Button(action: runCheck) {
                HStack(spacing: 8) {
                    if checking { ProgressView().tint(Back).scaleEffect(0.8) }
                    Text(seen.say("help.check")).brand(14, 700).foregroundStyle(Back)
                }
                .padding(.horizontal, 18)
                .frame(height: 40)
                .background(Color.white, in: Capsule())
            }
            .buttonStyle(.plain)
            .disabled(checking)
            .saysItsWords()

            if let checkResult {
                Text(checkResult).brand(13, 500).foregroundStyle(Muted)
            }
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Plate, in: RoundedRectangle(cornerRadius: Corner.panel))
    }

    private func helpCard(title: String, body: String) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title).brand(15, 700).foregroundStyle(.white)
            if !body.isEmpty {
                Text(body).brand(14, 400).foregroundStyle(Muted)
            }
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Plate, in: RoundedRectangle(cornerRadius: Corner.panel))
    }

    private func runCheck() {
        checking = true
        checkResult = nil
        let start = Date()
        Task {
            let answer = await shell.read("/v1/health")
            let ms = max(1, Int(Date().timeIntervalSince(start) * 1000))
            if answer != nil {
                checkResult = seen.say("help.check.ok").fill("brand", seen.brand).fill("ms", ms)
            } else {
                checkResult = seen.say("help.check.fail").fill("brand", seen.brand)
            }
            checking = false
        }
    }
}
