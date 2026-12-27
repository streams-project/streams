import Contract
import Ports
import SurfacesShared
import SwiftUI

extension Profile: Identifiable {}

struct MacProfilesView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var managing = false
    @State private var pinTarget: Profile?
    @State private var editingProfile: Profile?
    @State private var showAdd = false

    var body: some SwiftUI.View {
        VStack(spacing: 32) {
            Spacer()
            VStack(spacing: 8) {
                Mark(42)
                Text(managing
                     ? macFallbackWord(seen, "profiles.manage", "Manage Profiles")
                     : macFallbackWord(seen, "profiles.choose.phone", "Who's watching?"))
                    .brand(30, 800)
                    .foregroundStyle(.white)
                    .accessibilityAddTraits(.isHeader)
            }

            let showAddTile = managing || seen.profiles.isEmpty
            let itemCount = seen.profiles.count + (showAddTile ? 1 : 0)
            let columnCount = max(1, min(itemCount, 5))
            let columns = Array(repeating: GridItem(.fixed(128), spacing: 24), count: columnCount)
            LazyVGrid(columns: columns, spacing: 24) {
                ForEach(seen.profiles, id: \.id) { profile in
                    profileTile(profile)
                }
                if showAddTile {
                    Button { showAdd = true } label: {
                        VStack(spacing: 10) {
                            RoundedRectangle(cornerRadius: Corner.card)
                                .fill(Raised)
                                .frame(width: 112, height: 112)
                                .overlay(Icon("icon_plus", 30, tint: .white))
                            Text(macFallbackWord(seen, "profile.add", "Add Profile"))
                                .brand(14, 600)
                                .foregroundStyle(.white)
                        }
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                }
            }
            .fixedSize(horizontal: true, vertical: false)

            Button {
                withAnimation(.easeInOut(duration: 0.2)) { managing.toggle() }
            } label: {
                Text(managing
                     ? macFallbackWord(seen, "common.done", "Done")
                     : macFallbackWord(seen, "profiles.edit", "Manage Profiles"))
                    .brand(14, 700)
                    .foregroundStyle(.white)
                    .padding(.horizontal, 22)
                    .frame(height: 40)
                    .background(Raised, in: RoundedRectangle(cornerRadius: Corner.button))
                    .overlay(RoundedRectangle(cornerRadius: Corner.button).stroke(Color.white.opacity(0.14), lineWidth: 1))
            }
            .buttonStyle(.plain)
            .saysItsWords()
            Spacer()
        }
        .padding(40)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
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

    private func profileTile(_ profile: Profile) -> some SwiftUI.View {
        Button {
            if managing {
                editingProfile = profile
            } else if profile.hasPin_p {
                pinTarget = profile
            } else {
                shell.act(.enterProfile(ActionEnterProfile(profile: profile.id)))
            }
        } label: {
            VStack(spacing: 10) {
                ZStack(alignment: .bottomTrailing) {
                    ZStack {
                        RoundedRectangle(cornerRadius: Corner.card)
                            .fill(profile.kids ? Join : Accent)
                        Text(String(profile.name.prefix(1)).uppercased())
                            .brand(40, 800)
                            .foregroundStyle(.white)
                        if profile.hasAvatar, !profile.avatar.isEmpty {
                            Art(shell.pictures, profile.avatar, box: CGSize(width: 112, height: 112))
                        }
                        if managing {
                            Color.black.opacity(0.48)
                            Icon("icon_pencil", 26, tint: .white)
                        }
                    }
                    .frame(width: 112, height: 112)
                    .clipShape(RoundedRectangle(cornerRadius: Corner.card))

                    if profile.kids {
                        Text(macFallbackWord(seen, "profile.badge.kids", "KIDS"))
                            .brand(9, 800)
                            .foregroundStyle(.white)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 2)
                            .background(Join, in: Capsule())
                            .padding(6)
                    }
                }

                HStack(spacing: 5) {
                    Text(profile.name)
                        .brand(14, 700)
                        .foregroundStyle(.white)
                        .lineLimit(1)
                    if profile.hasPin_p {
                        Icon("icon_locked", 12, tint: Muted)
                    }
                }
            }
        }
        .buttonStyle(.plain)
        .says(profile.name)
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
            Text(macFallbackWord(seen, "profile.pin.enter", "Enter PIN for \(profile.name)"))
                .brand(18, 700)
                .foregroundStyle(.white)
            SecureField("0000", text: $pin)
                .textFieldStyle(.plain)
                .multilineTextAlignment(.center)
                .padding(12)
                .frame(width: 180)
                .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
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
        .frame(width: 340)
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
    @State private var pin = ""
    @State private var saving = false

    init(shell: Shell, seen: Seen, existing: Profile?, onDone: @escaping () -> Void) {
        self.shell = shell
        self.seen = seen
        self.existing = existing
        self.onDone = onDone
        _name = State(initialValue: existing?.name ?? "")
        _isKids = State(initialValue: existing?.kids ?? false)
    }

    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 16) {
            Text(existing == nil ? macFallbackWord(seen, "profile.add", "Add Profile") : macFallbackWord(seen, "profiles.edit", "Edit Profile"))
                .brand(20, 700)
                .foregroundStyle(.white)
            TextField(macFallbackWord(seen, "profile.name", "Name"), text: $name)
                .textFieldStyle(.plain)
                .padding(10)
                .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                .foregroundStyle(.white)
            Toggle(macFallbackWord(seen, "profile.badge.kids", "Kids profile"), isOn: $isKids)
                .tint(Accent)
            SecureField(macFallbackWord(seen, "profile.pin.optional", "Optional 4-digit PIN"), text: $pin)
                .textFieldStyle(.plain)
                .padding(10)
                .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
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
                Button(macFallbackWord(seen, "common.save", "Save")) {
                    save()
                }
                .disabled(saving || name.trimmingCharacters(in: .whitespaces).isEmpty)
            }
        }
        .padding(24)
        .frame(width: 380)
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
