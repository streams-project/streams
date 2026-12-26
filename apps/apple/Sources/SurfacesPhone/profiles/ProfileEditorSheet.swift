import Contract
import Ports
import SurfacesShared
import SwiftUI

struct ProfileEditorSheet: View {
    let shell: Shell
    let seen: Seen
    let existing: Profile?
    let onDone: () -> Void

    @State private var name: String
    @State private var isKids: Bool
    @State private var pin: String = ""
    @State private var saving = false
    @State private var error: String?

    init(shell: Shell, seen: Seen, existing: Profile?, onDone: @escaping () -> Void) {
        self.shell = shell
        self.seen = seen
        self.existing = existing
        self.onDone = onDone
        _name = State(initialValue: existing?.name ?? "")
        _isKids = State(initialValue: existing?.kids ?? false)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack {
                Text(existing == nil ? seen.say("profile.add") : seen.say("profiles.edit"))
                    .brand(20, 700)
                    .foregroundStyle(.white)
                    .accessibilityAddTraits(.isHeader)
                Spacer()
                Button(action: onDone) {
                    Icon("icon_back", 18, tint: Muted).padding(8)
                }
                .buttonStyle(.plain)
                .says(seen.say("common.cancel"))
            }

            TextField("", text: $name, prompt: Text(seen.say("profile.name")))
                .textInputAutocapitalization(.words)
                .padding(14)
                .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                .foregroundStyle(.white)
                .accessibilityLabel(seen.say("profile.name"))

            Toggle(isOn: $isKids) {
                Text(seen.say("profile.badge.kids"))
                    .brand(15, 600)
                    .foregroundStyle(.white)
            }
            .tint(Accent)
            .saysSwitch(seen.say("profile.badge.kids"))

            SecureField("", text: $pin, prompt: Text(seen.say("profile.lock.pin.help")))
                .keyboardType(.numberPad)
                .padding(14)
                .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                .foregroundStyle(.white)
                .accessibilityLabel(seen.say("say.pin"))
                .onChange(of: pin) { _, next in
                    let digits = next.filter(\.isNumber)
                    pin = String(digits.prefix(4))
                }

            if let error, !error.isEmpty {
                Text(error).brand(13, 500).foregroundStyle(Join)
            }

            Button(action: save) {
                Group {
                    if saving {
                        ProgressView().tint(Back)
                    } else {
                        Text(seen.say("common.done")).brand(16, 700)
                    }
                }
                .frame(maxWidth: .infinity, minHeight: 48)
            }
            .disabled(saving || name.trimmingCharacters(in: .whitespaces).isEmpty)
            .background(Color.white, in: Capsule())
            .foregroundStyle(Back)
            .saysItsWords()

            if let existing, seen.profiles.count > 1 {
                Button(action: { remove(existing) }) {
                    Text(seen.say("profile.delete"))
                        .brand(15, 700)
                        .foregroundStyle(Join)
                        .frame(maxWidth: .infinity, minHeight: 44)
                }
                .disabled(saving)
                .saysItsWords()
            }

            Spacer()
        }
        .padding(24)
        .background(Back.ignoresSafeArea())
    }

    private func save() {
        let trimmed = name.trimmingCharacters(in: .whitespaces)
        guard !trimmed.isEmpty else { return }
        saving = true
        error = nil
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
                if existing != nil {
                    shell.keep(updated)
                } else {
                    shell.keepAll(seen.profiles + [updated])
                }
                onDone()
            } else {
                error = seen.say("error.try_again")
            }
            saving = false
        }
    }

    private func remove(_ profile: Profile) {
        saving = true
        error = nil
        Task {
            let reply = await shell.write("DELETE", "/v1/profiles/\(profile.id)")
            if reply != nil {
                shell.keepAll(seen.profiles.filter { $0.id != profile.id })
                onDone()
            } else {
                error = seen.say("error.try_again")
            }
            saving = false
        }
    }
}
