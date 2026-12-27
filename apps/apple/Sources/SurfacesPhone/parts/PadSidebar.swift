import Contract
import Ports
import SurfacesShared
import SwiftUI

/// Persistent left navigation rail shown on expanded (iPad landscape / wide) viewports so the
/// tablet adapts navigation to window size instead of stretching the phone's floating bottom bar.
struct PadSidebar: View {
    let shell: Shell
    let seen: Seen
    let here: String

    var body: some View {
        let items = makeBarItems(shell: shell, seen: seen, here: here)
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 10) {
                Mark(28)
                Text(seen.brand)
                    .brand(16, 700)
                    .foregroundStyle(.white)
                    .lineLimit(1)
            }
            .padding(.horizontal, 16)
            .padding(.top, 20)
            .padding(.bottom, 16)

            ForEach(items) { item in
                Button(action: item.go) {
                    HStack(spacing: 12) {
                        Icon(item.icon, 20, tint: item.here ? .white : Muted)
                        Text(item.word)
                            .brand(15, item.here ? 700 : 500)
                            .foregroundStyle(item.here ? .white : Muted)
                            .lineLimit(1)
                        Spacer()
                    }
                    .padding(.horizontal, 14)
                    .frame(height: 44)
                    .background(item.here ? Raised : Color.clear, in: RoundedRectangle(cornerRadius: Corner.button))
                }
                .buttonStyle(.plain)
                .padding(.horizontal, 10)
                .saysItsWords(on: item.here)
            }

            Divider()
                .overlay(Color.white.opacity(0.08))
                .padding(.horizontal, 16)
                .padding(.vertical, 8)

            if seen.active != nil || !seen.profiles.isEmpty {
                sidebarLink(
                    icon: "icon_bell",
                    label: seen.say("notifications.title"),
                    here: here == "notifications",
                    badge: seen.unreadNotifications
                ) {
                    shell.go(Address.notifications)
                }
                sidebarLink(
                    icon: "icon_user",
                    label: seen.say("profiles.choose.phone"),
                    here: false
                ) {
                    shell.go(Address.profiles)
                }
            }
            sidebarLink(
                icon: "icon_more",
                systemIcon: "gearshape",
                label: seen.say("settings.title"),
                here: here == "settings"
            ) {
                shell.go(Address.settings)
            }
            sidebarLink(
                icon: "icon_question",
                label: seen.say("help.title"),
                here: here == "help"
            ) {
                shell.go(Address.help)
            }

            Spacer()
        }
        .frame(width: 228)
        .frame(maxHeight: .infinity)
        .background(Plate)
        .overlay(alignment: .trailing) {
            Rectangle().fill(Color.white.opacity(0.08)).frame(width: 1)
        }
    }

    private func sidebarLink(icon: String, systemIcon: String? = nil, label: String, here: Bool, badge: Int = 0, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 12) {
                if let systemIcon {
                    Image(systemName: systemIcon)
                        .font(.system(size: 16, weight: .medium))
                        .foregroundStyle(here ? .white : Muted)
                        .frame(width: 20, height: 20)
                } else {
                    Icon(icon, 20, tint: here ? .white : Muted)
                }
                Text(label)
                    .brand(14, here ? 700 : 500)
                    .foregroundStyle(here ? .white : Muted)
                    .lineLimit(1)
                Spacer()
                if badge > 0 {
                    Text(number(badge))
                        .brand(11, 700)
                        .foregroundStyle(.white)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2)
                        .background(Join, in: Capsule())
                }
            }
            .padding(.horizontal, 14)
            .frame(height: 40)
            .background(here ? Raised : Color.clear, in: RoundedRectangle(cornerRadius: Corner.button))
        }
        .buttonStyle(.plain)
        .padding(.horizontal, 10)
        .saysItsWords(on: here)
    }
}
