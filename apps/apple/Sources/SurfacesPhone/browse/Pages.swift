import Contract
import Ports
import SwiftUI

/// The main browse pages under the bottom bar.
struct Pages: View {
    let shell: Shell
    let seen: Seen
    let search: SearchState?
    @State private var ownedSearch = SearchState()

    init(shell: Shell, seen: Seen, search: SearchState? = nil) {
        self.shell = shell
        self.seen = seen
        self.search = search
    }

    var body: some View {
        switch seen.route?.screen {
        case .search:
            SearchView(shell: shell, seen: seen, state: search ?? ownedSearch)
        case .settings:
            SettingsView(shell: shell, seen: seen)
        case .help:
            HelpView(shell: shell, seen: seen)
        default:
            Home(shell: shell, seen: seen)
        }
    }
}
