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
    @Environment(\.macWindowButtons) private var windowButtons
    let shell: Shell
    let seen: Seen

    @State private var managing = false
    @State private var hoveredId: String?
    @State private var pinTarget: Profile?
    @State private var editingProfile: Profile?
    @State private var showAdd = false
    @State private var hello: Hello?

    var body: some SwiftUI.View {
        GeometryReader { geo in
            let compact = geo.size.width < 940
            let showAddTile = macCanAddProfile(count: seen.profiles.count, hello: hello)
            let columnCount = max(1, min(seen.profiles.count + (showAddTile ? 1 : 0), 5))
            let gap: CGFloat = compact ? 8 : 14
            let available = geo.size.width - 2 * macPageMargin(for: geo.size.width) - CGFloat(columnCount - 1) * gap
            let avatarSize = min(compact ? 112 : 132, floor(available / CGFloat(columnCount)) - 24)
            let margin = macPageMargin(for: geo.size.width)
            let leadingPad: CGFloat = seen.rtl ? margin : max(margin, windowButtons)

            ZStack {
                Color.black.ignoresSafeArea()

                // Ambient brand accent glow from the top (`note 132`)
                RadialGradient(
                    colors: [Accent.opacity(0.20), Accent.opacity(0.055), Color.clear],
                    center: .top,
                    startRadius: 12,
                    endRadius: max(geo.size.width, geo.size.height) * 0.65
                )
                .ignoresSafeArea()
                .accessibilityHidden(true)

                VStack(spacing: 0) {
                    // Subtle top-left brand lockup with traffic-light clearance
                    HStack(spacing: 10) {
                        Mark(24)
                        if !seen.brand.isEmpty {
                            Text(seen.brand)
                                .brand(17, 800)
                                .foregroundStyle(.white)
                        }
                        Spacer()
                    }
                    .padding(.leading, leadingPad)
                    .padding(.trailing, seen.rtl ? max(margin, windowButtons) : margin)
                    .frame(height: macChromeHeight)

                    Spacer()

                    VStack(spacing: compact ? 20 : 26) {
                        Text(managing
                             ? macFallbackWord(seen, "profiles.manage", "Manage Profiles")
                             : macFallbackWord(seen, "profiles.choose", "Who's watching?"))
                            .brand(compact ? 26 : 32, 700)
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
                            HStack(spacing: 7) {
                                if !managing { Icon("icon_pencil", 15, tint: .white) }
                                Text(managing
                                     ? macFallbackWord(seen, "common.done", "Done")
                                     : macFallbackWord(seen, "profiles.manage", "Manage Profiles"))
                                    .brand(14, 600)
                            }
                            .foregroundStyle(managing ? Back : .white.opacity(hoveredId == "__manage" ? 1.0 : 0.78))
                            .padding(.horizontal, 26)
                            .frame(height: 40)
                            .background(
                                managing ? Color.white : Color.white.opacity(hoveredId == "__manage" ? 0.12 : 0.04),
                                in: MacRounded(Corner.button)
                            )
                            .macGlass(Corner.button, lit: hoveredId == "__manage")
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
        .task {
            hello = await shell.read("/v1/hello").flatMap { try? Hello(serializedBytes: $0) }
        }
        .sheet(item: $pinTarget) { profile in
            MacPinSheet(shell: shell, seen: seen, profile: profile) { pinTarget = nil }
        }
        .sheet(item: $editingProfile) { profile in
            MacProfileEditorSheet(shell: shell, seen: seen, existing: profile) { editingProfile = nil }
        }
        .sheet(isPresented: $showAdd) {
            MacProfileEditorSheet(shell: shell, seen: seen, existing: nil) { showAdd = false }
        }
    }

    private func profileTile(_ profile: Profile, size: CGFloat) -> some SwiftUI.View {
        let isHovered = hoveredId == profile.id
        let avatarRadius = Corner.field
        let focusRadius = isHovered && avatarRadius > 0 ? avatarRadius + 2 : avatarRadius
        return Button {
            if managing {
                editingProfile = profile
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
                    .shadow(color: .black.opacity(isHovered ? 0.55 : 0.30), radius: isHovered ? 16 : 8, y: isHovered ? 8 : 4)

                    if profile.kids {
                        Text(macFallbackWord(seen, "profile.badge.kids", "KIDS"))
                            .brand(10, 800)
                            .foregroundStyle(.white)
                            .padding(.horizontal, 7)
                            .padding(.vertical, 3)
                            .background(Color.black.opacity(0.64), in: RoundedRectangle(cornerRadius: Corner.chip, style: .continuous))
                            .shadow(color: .black.opacity(0.32), radius: 4, y: 2)
                            .padding(8)
                    }
                }

                HStack(spacing: 5) {
                    Text(profile.name)
                        .brand(16, isHovered ? 600 : 500)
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
                    .brand(16, isHovered ? 600 : 500)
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
    let onDismiss: () -> Void

    @State private var pin = ""

    var body: some SwiftUI.View {
        VStack(spacing: 18) {
            ProfileAvatar(pictures: shell.pictures, profile: profile, server: seen.server, size: 64, cornerRadius: Corner.field)
            Text(macFallbackWord(seen, "profile.pin.enter", "Enter PIN for \(profile.name)"))
                .brand(18, 700)
                .foregroundStyle(.white)
            SecureField("0000", text: $pin)
                .textFieldStyle(.plain)
                .multilineTextAlignment(.center)
                .padding(12)
                .frame(width: 180)
                .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field, style: .continuous))
                .foregroundStyle(.white)
                .onChange(of: pin) { _, next in
                    pin = String(next.filter(\.isNumber).prefix(4))
                    if pin.count == 4 {
                        shell.act(.enterProfile(ActionEnterProfile(pin: pin, profile: profile.id)))
                        onDismiss()
                    }
                }
            HStack(spacing: 12) {
                Button(macFallbackWord(seen, "common.cancel", "Cancel"), action: onDismiss)
                    .keyboardShortcut(.escape, modifiers: [])
                Button(macFallbackWord(seen, "common.done", "Enter")) {
                    guard pin.count == 4 else { return }
                    shell.act(.enterProfile(ActionEnterProfile(pin: pin, profile: profile.id)))
                    onDismiss()
                }
                .disabled(pin.count != 4)
            }
        }
        .padding(28)
        .frame(width: 360)
        .background(Back)
    }
}

private struct MacProfileEditorSheet: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let existing: Profile?
    let onDone: () -> Void

    @State private var name: String
    @State private var isKids: Bool
    @State private var selectedAvatar: String
    @State private var pin = ""
    @State private var saving = false

    init(shell: Shell, seen: Seen, existing: Profile?, onDone: @escaping () -> Void) {
        self.shell = shell
        self.seen = seen
        self.existing = existing
        self.onDone = onDone
        _name = State(initialValue: existing?.name ?? "")
        _isKids = State(initialValue: existing?.kids ?? false)
        _selectedAvatar = State(initialValue: (existing?.hasAvatar == true ? existing?.avatar : nil) ?? "")
    }

    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 16) {
            Text(existing == nil ? macFallbackWord(seen, "profile.add", "Add Profile") : macFallbackWord(seen, "profiles.edit", "Edit Profile"))
                .brand(20, 700)
                .foregroundStyle(.white)

            // Brand avatar picker strip
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 10) {
                    ForEach(bundledBrandAvatarNames, id: \.self) { avatarName in
                        let path = "/avatars/\(avatarName).webp"
                        let chosen = selectedAvatar == path
                        Button {
                            selectedAvatar = path
                        } label: {
                            Group {
                                if let img = bundledAvatarImage(named: avatarName) {
                                    img.resizable().scaledToFill()
                                } else {
                                    Color.gray
                                }
                            }
                            .frame(width: 52, height: 52)
                            .clipShape(RoundedRectangle(cornerRadius: Corner.field, style: .continuous))
                            .overlay(
                                RoundedRectangle(cornerRadius: chosen && Corner.field > 0 ? Corner.field + 2 : Corner.field, style: .continuous)
                                    .stroke(chosen ? Color.white : Color.white.opacity(0.12), lineWidth: chosen ? 2.5 : 1)
                                    .padding(chosen ? -2 : 0)
                            )
                        }
                        .buttonStyle(.plain)
                        .says(avatarName, on: chosen)
                    }
                }
                .padding(.vertical, 4)
            }

            TextField(macFallbackWord(seen, "profile.name", "Name"), text: $name)
                .textFieldStyle(.plain)
                .padding(10)
                .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field, style: .continuous))
                .foregroundStyle(.white)
            Toggle(macFallbackWord(seen, "profile.badge.kids", "Kids profile"), isOn: $isKids)
                .tint(Accent)
            SecureField(macFallbackWord(seen, "profile.pin.optional", "Optional 4-digit PIN"), text: $pin)
                .textFieldStyle(.plain)
                .padding(10)
                .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field, style: .continuous))
                .foregroundStyle(.white)
            HStack {
                if let existing, seen.profiles.count > 1 {
                    Button(role: .destructive) {
                        Task {
                            if await shell.write("DELETE", "/v1/profiles/\(existing.id)") != nil {
                                shell.keepAll(seen.profiles.filter { $0.id != existing.id })
                                onDone()
                            }
                        }
                    } label: {
                        Text(macFallbackWord(seen, "common.delete", "Delete")).foregroundStyle(Join)
                    }
                }
                Spacer()
                Button(macFallbackWord(seen, "common.cancel", "Cancel"), action: onDone)
                    .keyboardShortcut(.escape, modifiers: [])
                Button(macFallbackWord(seen, "common.save", "Save")) {
                    save()
                }
                .disabled(saving || name.trimmingCharacters(in: .whitespaces).isEmpty)
            }
        }
        .padding(24)
        .frame(width: 440)
        .background(Back)
    }

    private func save() {
        let trimmed = name.trimmingCharacters(in: .whitespaces)
        guard !trimmed.isEmpty else { return }
        saving = true
        Task {
            let reply: Data?
            if let existing {
                let body = (try? ProfileUpdate.with {
                    $0.name = trimmed
                    $0.kids = isKids
                    if !selectedAvatar.isEmpty { $0.avatar = selectedAvatar }
                }.serializedData()) ?? Data()
                reply = await shell.write("PATCH", "/v1/profiles/\(existing.id)", body)
            } else {
                let body = (try? ProfileCreate.with {
                    $0.name = trimmed
                    $0.kids = isKids
                }.serializedData()) ?? Data()
                reply = await shell.write("POST", "/v1/profiles", body)
            }
            if let reply, var updated = try? Profile(serializedBytes: reply) {
                if existing == nil, !selectedAvatar.isEmpty {
                    let avatarBody = (try? ProfileUpdate.with { $0.avatar = selectedAvatar }.serializedData()) ?? Data()
                    if let patched = await shell.write("PATCH", "/v1/profiles/\(updated.id)", avatarBody),
                       let withAvatar = try? Profile(serializedBytes: patched) {
                        updated = withAvatar
                    }
                }
                if pin.count == 4 {
                    let pinBody = (try? PinSet.with { $0.pin = pin }.serializedData()) ?? Data()
                    if await shell.write("PUT", "/v1/profiles/\(updated.id)/pin", pinBody) != nil {
                        updated.hasPin_p = true
                    }
                }
                if existing != nil { shell.keep(updated) } else { shell.keepAll(seen.profiles + [updated]) }
                onDone()
            }
            saving = false
        }
    }
}
