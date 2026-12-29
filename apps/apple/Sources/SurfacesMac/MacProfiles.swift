import Contract
import Ports
import SurfacesShared
import SwiftUI

extension Profile: Identifiable {}

func macCanAddProfile(count: Int, hello: Hello?) -> Bool {
    let limits = hello.flatMap { $0.hasLimits ? $0.limits : nil }
    return count < (limits.flatMap { $0.hasProfilesMax ? Int($0.profilesMax) : nil } ?? 5)
}

struct MacProfilesView: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    /// What the account pages sent the viewer here for, and the way back to them when it is done.
    var sent: MacSent?
    var goBack: () -> Void = {}

    @State private var managing = false
    @State private var hoveredId: String?
    @State private var pinTarget: Profile?
    /// The profile whose own settings are open, in the place of the faces.
    @State var opened: String?
    @State private var showAdd = false
    @State private var hello: Hello?

    private var pinDigits: Int {
        hello.flatMap { $0.hasLimits && $0.limits.hasPinDigits ? Int($0.limits.pinDigits) : nil } ?? 4
    }

    var body: some SwiftUI.View {
        Group {
            // A profile the account no longer has leaves the faces where they were.
            if let person = seen.profiles.first(where: { $0.id == opened }) {
                MacProfileSettings(shell: shell, seen: seen, person: person, pinDigits: pinDigits) {
                    if sent == nil { opened = nil } else { goBack() }
                }
            } else {
                faces
            }
        }
        .task {
            hello = await shell.read("/v1/hello").flatMap { try? Hello(serializedBytes: $0) }
        }
        .sheet(item: $pinTarget) { profile in
            MacPinSheet(shell: shell, seen: seen, profile: profile, digits: pinDigits) { pinTarget = nil }
        }
        .sheet(isPresented: $showAdd) {
            MacAddProfileSheet(shell: shell, seen: seen) {
                showAdd = false
                if sent != nil { goBack() }
            }
        }
        .onAppear {
            switch sent {
            case .profile(let id): opened = id
            case .add: showAdd = true
            case nil: break
            }
        }
    }

    private var faces: some SwiftUI.View {
        GeometryReader { geo in
            let compact = geo.size.width < 940
            let showAddTile = macCanAddProfile(count: seen.profiles.count, hello: hello)
            let columnCount = max(1, min(seen.profiles.count + (showAddTile ? 1 : 0), 5))
            let gap: CGFloat = 8
            let available = geo.size.width - 2 * macPageMargin(for: geo.size.width) - CGFloat(columnCount - 1) * gap
            let avatarSize = min(compact ? 120 : 152, floor(available / CGFloat(columnCount)) - 24)
            let margin = macPageMargin(for: geo.size.width)

            ZStack {
                Wash()

                VStack(spacing: 0) {
                    MacEntranceBar(brand: seen.brand, rtl: seen.rtl, back: nil) { EmptyView() }

                    Spacer()

                    VStack(spacing: compact ? 26 : 34) {
                        Text(managing
                             ? macFallbackWord(seen, "profiles.manage", "Manage Profiles")
                             : macFallbackWord(seen, "profiles.who", "Who's watching?"))
                            .brand(compact ? 36 : 48, 800)
                            .tracking(compact ? -1.2 : -1.7)
                            .foregroundStyle(.white)
                            .accessibilityAddTraits(.isHeader)

                        let tileWidth = avatarSize + 24
                        let columns = Array(repeating: GridItem(.fixed(tileWidth), spacing: gap), count: columnCount)

                        LazyVGrid(columns: columns, spacing: 20) {
                            ForEach(seen.profiles, id: \.id) { profile in
                                profileTile(profile, size: avatarSize)
                            }
                            if showAddTile {
                                addTile(size: avatarSize)
                            }
                        }
                        .fixedSize(horizontal: true, vertical: false)

                        Button {
                            withAnimation(.easeInOut(duration: 0.18)) { managing.toggle() }
                        } label: {
                            HStack(spacing: 9) {
                                if !managing { Icon("icon_pencil", 16, tint: .white) }
                                Text(managing
                                     ? macFallbackWord(seen, "common.done", "Done")
                                     : macFallbackWord(seen, "profiles.manage", "Manage Profiles"))
                                    .brand(15, 600)
                            }
                            .foregroundStyle(managing ? Back : .white)
                            .padding(.horizontal, 24)
                            .frame(height: 46)
                            .background(
                                managing ? Color.white : Color.white.opacity(hoveredId == "__manage" ? 0.20 : 0.14),
                                in: MacRounded(Corner.button)
                            )
                        }
                        .buttonStyle(.plain)
                        .onHover { hoveredId = $0 ? "__manage" : (hoveredId == "__manage" ? nil : hoveredId) }
                        .saysItsWords()
                    }
                    .padding(.horizontal, margin)

                    Spacer()
                    Spacer().frame(height: 28)
                }
            }
        }
    }

    private func profileTile(_ profile: Profile, size: CGFloat) -> some SwiftUI.View {
        let isHovered = hoveredId == profile.id
        let avatarRadius = Corner.field
        let focusRadius = isHovered && avatarRadius > 0 ? avatarRadius + 2 : avatarRadius
        return Button {
            if managing {
                opened = profile.id
            } else if profile.hasPin_p {
                pinTarget = profile
            } else {
                shell.act(.enterProfile(ActionEnterProfile(profile: profile.id)))
            }
        } label: {
            VStack(spacing: 12) {
                ZStack(alignment: .bottomTrailing) {
                    ZStack {
                        ProfileAvatar(
                            pictures: shell.pictures,
                            profile: profile,
                            server: seen.server,
                            size: size,
                            cornerRadius: avatarRadius
                        )
                        if managing {
                            RoundedRectangle(cornerRadius: avatarRadius, style: .continuous)
                                .fill(Color.black.opacity(0.52))
                            Icon("icon_pencil", 30, tint: .white)
                        }
                    }
                    .frame(width: size, height: size)
                    .overlay(
                        RoundedRectangle(cornerRadius: focusRadius, style: .continuous)
                            .stroke(isHovered ? Color.white : Color.clear, lineWidth: 2.5)
                            .padding(isHovered ? -2.5 : 0)
                    )

                    if profile.kids {
                        Text(macFallbackWord(seen, "profile.badge.kids", "KIDS"))
                            .brand(12, 700)
                            .foregroundStyle(.white)
                            .padding(.horizontal, 9)
                            .frame(height: 22)
                            .background(Color.black.opacity(0.62), in: MacRounded(Corner.chipEnd))
                            .padding(8)
                    }
                }

                HStack(spacing: 5) {
                    Text(profile.name)
                        .brand(18, 500)
                        .foregroundStyle(isHovered ? .white : .white.opacity(0.74))
                        .lineLimit(1)
                    if profile.hasPin_p {
                        Icon("icon_locked", 13, tint: isHovered ? .white : Muted)
                    }
                }
            }
            .padding(12)
            .background(
                // Desktop hover plate (`note 132`: white at 8.5%)
                isHovered ? Color.white.opacity(0.085) : Color.clear,
                in: RoundedRectangle(cornerRadius: Corner.panel, style: .continuous)
            )
            .scaleEffect(isHovered ? 1.03 : 1.0)
            .animation(.easeOut(duration: 0.14), value: isHovered)
        }
        .buttonStyle(.plain)
        .onHover { hovering in
            hoveredId = hovering ? profile.id : (hoveredId == profile.id ? nil : hoveredId)
        }
        .says(profile.name)
    }

    private func addTile(size: CGFloat) -> some SwiftUI.View {
        let isHovered = hoveredId == "__add"
        let avatarRadius = Corner.field
        let focusRadius = isHovered && avatarRadius > 0 ? avatarRadius + 2 : avatarRadius
        return Button { showAdd = true } label: {
            VStack(spacing: 12) {
                RoundedRectangle(cornerRadius: avatarRadius, style: .continuous)
                    .fill(Color.white.opacity(isHovered ? 0.14 : 0.07))
                    .frame(width: size, height: size)
                    .overlay(
                        RoundedRectangle(cornerRadius: focusRadius, style: .continuous)
                            .stroke(isHovered ? Color.white : Color.clear, lineWidth: 2)
                            .padding(isHovered ? -2 : 0)
                    )
                    .overlay(Icon("icon_plus", 36, tint: .white.opacity(isHovered ? 1.0 : 0.8)))

                Text(macFallbackWord(seen, "profile.add", "Add Profile"))
                    .brand(18, 500)
                    .foregroundStyle(isHovered ? .white : .white.opacity(0.74))
                    .lineLimit(1)
            }
            .padding(12)
            .background(
                isHovered ? Color.white.opacity(0.085) : Color.clear,
                in: RoundedRectangle(cornerRadius: Corner.panel, style: .continuous)
            )
            .scaleEffect(isHovered ? 1.03 : 1.0)
            .animation(.easeOut(duration: 0.14), value: isHovered)
        }
        .buttonStyle(.plain)
        .onHover { hovering in
            hoveredId = hovering ? "__add" : (hoveredId == "__add" ? nil : hoveredId)
        }
        .saysItsWords()
    }
}

private struct MacPinSheet: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let profile: Profile
    let digits: Int
    let onDismiss: () -> Void

    @State private var pin = ""
    @FocusState private var focus: MacEntry?

    var body: some SwiftUI.View {
        VStack(spacing: 22) {
            ProfileAvatar(pictures: shell.pictures, profile: profile, server: seen.server, size: 72, cornerRadius: Corner.field)
            Text(seen.say("profile.pin.enter"))
                .brand(20, 700)
                .foregroundStyle(.white)
                .multilineTextAlignment(.center)
            MacCodeBoxes(label: seen.say("say.pin"), digits: digits, code: $pin, focus: $focus, secret: true, submit: enter)
                .onChange(of: pin) { _, next in
                    if next.count == digits { enter() }
                }
            MacPill(word: seen.say("common.cancel"), quiet: true, act: onDismiss)
                .keyboardShortcut(.escape, modifiers: [])
        }
        .padding(32)
        .frame(width: 420)
        .background(Plate)
        .onAppear { focus = .code }
    }

    private func enter() {
        guard pin.count == digits else { return }
        shell.act(.enterProfile(ActionEnterProfile(pin: pin, profile: profile.id)))
        onDismiss()
    }
}

/// A profile the account does not have yet: its name, and whether it is a child's. Everything else
/// is on the new profile's own page.
private struct MacAddProfileSheet: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let onDone: () -> Void

    @State private var name = ""
    @State private var kids = false
    @State private var trouble: String?
    @State private var busy = false
    @FocusState private var focus: MacEntry?

    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 20) {
            Text(seen.say("profile.add"))
                .brand(28, 700)
                .foregroundStyle(.white)
                .accessibilityAddTraits(.isHeader)
            MacEntryField(label: seen.say("profile.name"), text: $name, entry: .name, focus: $focus, submit: add)
            Toggle(isOn: $kids) {
                Text(seen.say("profile.add.kids"))
                    .brand(16, 500)
                    .foregroundStyle(.white)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .toggleStyle(.switch)
            .tint(Accent)
            if let trouble { MacTrouble(words: trouble) }
            HStack(spacing: 12) {
                MacPill(word: seen.say("common.save"), busy: busy, waiting: busy, act: add)
                MacPill(word: seen.say("common.cancel"), quiet: true, act: onDone)
                    .keyboardShortcut(.escape, modifiers: [])
            }
        }
        .padding(32)
        .frame(width: 480)
        .background(Plate)
        .onAppear { focus = .name }
    }

    private func add() {
        guard !busy else { return }
        let name = name.trimmingCharacters(in: .whitespaces)
        guard !name.isEmpty else {
            trouble = seen.say("error.name")
            focus = .name
            return
        }
        busy = true
        trouble = nil
        Task {
            let body = (try? ProfileCreate.with {
                $0.name = name
                $0.kids = kids
            }.serializedData()) ?? Data()
            let answer = await shell.write("POST", "/v1/profiles", body)
            busy = false
            if let made = answer.flatMap({ try? Profile(serializedBytes: $0) }) {
                shell.keepAll(seen.profiles + [made])
                onDone()
            } else {
                trouble = seen.say("problem-failed")
            }
        }
    }
}
