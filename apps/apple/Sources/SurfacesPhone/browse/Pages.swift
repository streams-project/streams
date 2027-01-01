import Contract
import Ports
import SwiftUI

/// The main browse pages under the bottom bar, each a page of its own.
struct Pages: View {
    let shell: Shell
    let seen: Seen
    let search: SearchState?
    /// The page to draw when another is open over it.
    let place: RouteTarget?
    @State private var ownedSearch = SearchState()

    init(shell: Shell, seen: Seen, search: SearchState? = nil, place: RouteTarget? = nil) {
        self.shell = shell
        self.seen = seen
        self.search = search
        self.place = place
    }

    var body: some View {
        // A page holds what it drew while the next answer comes. In another profile it starts anew.
        page.id(seen.scope)
    }

    @ViewBuilder private var page: some View {
        let route = place ?? seen.route
        switch route?.screen {
        case .search: SearchView(shell: shell, seen: seen, state: search ?? ownedSearch)
        case .settings: SettingsView(shell: shell, seen: seen)
        case .help: HelpView(shell: shell, seen: seen)
        case .notifications: NotificationsView(shell: shell, seen: seen)
        case .mine: Mine(shell: shell, seen: seen)
        case .myList: MyList(shell: shell, seen: seen)
        case .activity: Viewed(shell: shell, seen: seen)
        case .new: NewPage(shell: shell, seen: seen)
        case .games: Games(shell: shell, seen: seen)
        default: Home(shell: shell, seen: seen, place: place)
        }
    }
}
