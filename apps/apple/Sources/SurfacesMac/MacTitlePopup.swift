import Contract
import Ports
import SurfacesShared
import SwiftUI

struct MacTitleBackground: Equatable {
    var route = RouteTarget(target: .home)
    var screen: Screen?
}

/// Keeps the browse route mounted while the host navigates among titles.
struct MacTitleTrail {
    private(set) var background = MacTitleBackground()
    private(set) var fromPage = false
    private(set) var titles: [TitleKey] = []
    private var opening: TitleKey?

    mutating func visit(_ route: RouteTarget?) {
        switch route?.target {
        case .title:
            guard let route, route.hasTitle, route.title != titles.last else { return }
            if opening != route.title && titles.dropLast().last == route.title {
                titles.removeLast()
            } else {
                titles.append(route.title)
            }
            opening = nil
        case .watch: break
        case .home, .kidsHome, .screen:
            if let route {
                if background.route != route { background = MacTitleBackground(route: route) }
                fromPage = true
            }
            titles.removeAll()
            opening = nil
        default:
            self = MacTitleTrail()
        }
    }

    mutating func keep(_ screen: Screen?) {
        if macScreenMatches(screen, route: background.route) { background.screen = screen }
    }

    mutating func open(_ title: TitleKey) { opening = title }

    func close(_ shell: Shell) {
        if fromPage {
            for _ in 0..<max(titles.count, 1) { shell.back() }
        } else {
            // A direct address has no browse entry to return to.
            for _ in titles.dropFirst() { shell.back() }
            shell.swap(Address.home)
        }
    }
}

@MainActor @Observable
final class MacTitleFocus {
    struct Origin: Equatable {
        let page: UUID
        let title: TitleKey
        var control: String? = nil
    }

    private var origin: Origin?
    private(set) var returning: Origin?

    func opened(_ title: TitleKey, on page: UUID, control: String? = nil) {
        returning = nil
        origin = Origin(page: page, title: title, control: control)
    }

    func left(restore: Bool) {
        if restore { returning = origin }
        origin = nil
    }
}

extension EnvironmentValues {
    @Entry var macTitleBackground: MacTitleBackground?
    @Entry var macTitleFocus: MacTitleFocus?
}

struct MacTitlePresentation {
    let width: CGFloat
    let close: () -> Void
    let related: (TitleKey) -> Void

    static let edge: CGFloat = 32
    static let inset: CGFloat = 48
    static let closeInset: CGFloat = 16

    static func width(in window: CGFloat) -> CGFloat? {
        guard window >= 960 else { return nil }
        return min(930, window - 2 * inset)
    }

    static func closeTop(panelTop: CGFloat) -> CGFloat {
        max(closeInset, panelTop + closeInset)
    }

    static let scrim = AnyTransition.asymmetric(
        insertion: .opacity.animation(.timingCurve(0.25, 0.1, 0.35, 1, duration: 0.3)),
        removal: .opacity.animation(.linear(duration: 0.25))
    )

    static func motion(in window: CGSize, still: Bool) -> AnyTransition {
        let fadeIn = AnyTransition.opacity.animation(.linear(duration: 0.117))
        let fadeOut = AnyTransition.opacity.animation(.linear(duration: 0.25))
        guard !still else { return .asymmetric(insertion: fadeIn, removal: fadeOut) }
        let origin = UnitPoint(x: 0.5, y: edge / max(1, window.height))
        let scale = AnyTransition.scale(scale: 0.8, anchor: origin)
        return .asymmetric(
            insertion: scale.animation(.timingCurve(0.21, 0, 0.07, 1, duration: 0.3)).combined(with: fadeIn),
            removal: scale.animation(.timingCurve(0.21, 0, 0.07, 1, duration: 0.25)).combined(with: fadeOut)
        )
    }
}

private struct MacTitlePanelBounds: PreferenceKey {
    static let defaultValue: Anchor<CGRect>? = nil
    static func reduce(value: inout Anchor<CGRect>?, nextValue: () -> Anchor<CGRect>?) {
        if let next = nextValue() { value = next }
    }
}

struct MacTitleDismissArea: SwiftUI.View {
    let close: () -> Void

    var body: some SwiftUI.View {
        Button(action: close) {
            Color.clear.contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .focusable(false)
        .accessibilityHidden(true)
    }
}

struct MacTitlePopup<Content: SwiftUI.View>: SwiftUI.View {
    let presentation: MacTitlePresentation
    let title: String
    let closeWord: String
    @ViewBuilder let content: () -> Content
    @State private var overClose = false
    @FocusState private var closeFocused: Bool

    var body: some SwiftUI.View {
        ScrollView {
            VStack(spacing: 0) {
                room
                content()
                    .frame(width: presentation.width)
                    .background(Plate)
                    .clipShape(MacRounded(Corner.panel))
                    .shadow(color: .black.opacity(0.6), radius: 64, y: 24)
                    .anchorPreference(key: MacTitlePanelBounds.self, value: .bounds) { $0 }
                room
            }
        }
        .scrollContentBackground(.hidden)
        .scrollIndicators(.never)
        .scrollClipDisabled()
        .frame(width: presentation.width)
        .overlayPreferenceValue(MacTitlePanelBounds.self) { panel in
            GeometryReader { window in
                closeButton
                    .padding(.trailing, MacTitlePresentation.closeInset)
                    .frame(maxWidth: .infinity, alignment: .trailing)
                    .offset(y: MacTitlePresentation.closeTop(panelTop: panel.map { window[$0].minY } ?? MacTitlePresentation.edge))
            }
        }
        .focusSection()
        .accessibilityElement(children: .contain)
        .accessibilityLabel(title)
        .accessibilityAction(.escape, presentation.close)
        .accessibilityIdentifier("title.popup")
        .task { closeFocused = true }
    }

    private var room: some SwiftUI.View {
        MacTitleDismissArea(close: presentation.close).frame(height: MacTitlePresentation.edge)
    }

    private var closeButton: some SwiftUI.View {
        Button(action: presentation.close) {
            SwiftUI.Image(systemName: "xmark")
                .font(.system(size: 13, weight: .semibold))
                .foregroundStyle(.white)
                .frame(width: 18, height: 18)
                .frame(width: 36, height: 36)
                .background(overClose ? Raised : Plate, in: Circle())
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .focused($closeFocused)
        .onHover { overClose = $0 }
        .keyboardShortcut(.escape, modifiers: [])
        .says(closeWord)
        .accessibilityIdentifier("title.close")
    }
}
