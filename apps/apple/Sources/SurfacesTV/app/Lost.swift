import Ports
import SwiftUI

/// How long the television waits for its server before saying it cannot reach it (`Lost.kt:46`:
/// twice `waitAtMost`, matching Android TV and Roku).
private let lostAfterNs: UInt64 = 16_000_000_000

/// Waits for the server while a startup route has no answer yet, then shows ``Lost`` (`Lost.kt:71`).
struct Reaching: View {
    let shell: Shell
    let seen: Seen
    @State private var lost = false

    var body: some View {
        Group {
            if lost {
                Lost(shell: shell, seen: seen)
            } else {
                Back
            }
        }
        .task(id: seen.server) {
            lost = false
            do { try await Task.sleep(nanoseconds: lostAfterNs) }
            catch { return }
            lost = true
        }
    }
}

/// The television cannot reach the server address it was given, said out loud, with a way to try
/// again (`Lost.kt:78-143`, Roku `Lost.tsx`).
public struct Lost: View {
    let shell: Shell
    let seen: Seen

    public init(shell: Shell, seen: Seen) {
        self.shell = shell
        self.seen = seen
    }

    public var body: some View {
        let words = seen.words
        let trouble = words["error.no_server"]
        let again = (words["say.try_again"].flatMap { $0.isEmpty ? nil : $0 })
            ?? (words["problem.retry"].flatMap { $0.isEmpty ? nil : $0 })
        let saying = sayBoth(sayBoth(trouble, again), seen.server)
        return ZStack {
            Back
            VStack(spacing: 0) {
                if let trouble, !trouble.isEmpty {
                    Text(trouble)
                        .brand(44, 700)
                        .foregroundStyle(.white)
                        .multilineTextAlignment(.center)
                        .frame(width: 1100.ref)
                        .accessibilityAddTraits(.isHeader)
                }
                Text(seen.server)
                    .brand(32)
                    .foregroundStyle(.white.opacity(0.75))
                    .multilineTextAlignment(.center)
                    .frame(width: 1100.ref)
                    .padding(.top, 24.ref)
                // The words come from the server, so this screen may have none. An arrow round is
                // drawn then, because a button with nothing in it says nothing.
                Group {
                    if let again {
                        Text(again).brand(32, 700).foregroundStyle(Back)
                    } else {
                        Icon("icon_restart", 40, tint: Back)
                    }
                }
                    .padding(.horizontal, 56.ref)
                    .padding(.vertical, 20.ref)
                    .background(Color.white, in: Capsule())
                    .padding(.top, 56.ref)
                    .says(sayBoth(again, seen.server), on: true)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .remote(says: saying) { word in
            if word == .ok {
                shell.retry()
                return true
            }
            return false
        }
    }
}
