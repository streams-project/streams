import Contract
import Ports
import SurfacesShared
import SwiftUI

// The phone's few in-between tones, each made from a brand colour so a new brand.json repaints them.

/// The phone's own ground, black as the reference's. Inside this module it stands in for the `Back`
/// every other app draws on, so no phone screen can take that one by mistake.
let Back = BrandPhone.background
/// The plate of the floating bar, and of the place on it in view.
let barFill = BrandPhone.bar
let barChosen = BrandPhone.barChosen
/// The plate of a sheet.
let sheetFill = BrandPhone.sheet
/// A line, a chip's edge, a card's edge.
let hairline = Color.white.opacity(0.10)
/// The plate under a chosen or pressed part of a dark surface.
let chosenFill = Color.white.opacity(0.09)
/// Words that are not the first thing to read, on a dark ground.
let quietInk = Color.white.opacity(0.75)

/// What a pressed control looks like: it dims at once and comes back over a short time.
struct Pressed: ButtonStyle {
    @Environment(\.isEnabled) private var enabled

    func makeBody(configuration: Configuration) -> some SwiftUI.View {
        configuration.label
            .contentShape(Rectangle())
            .opacity(enabled ? (configuration.isPressed ? 0.6 : 1) : 0.4)
            .animation(.easeOut(duration: configuration.isPressed ? 0.05 : 0.2), value: configuration.isPressed)
    }
}

/// How a page or a sheet comes in: from this edge, or where it stands for a viewer who asked the
/// system for less movement.
func comes(from edge: Edge, _ still: Bool) -> AnyTransition {
    still ? .opacity : .move(edge: edge)
}

/// A day in the viewer's own month names and digits: `12 Jan`, or with its weekday.
func dayWords(_ day: CalendarDay, _ language: String, _ template: String = "dMMM", today: Date = Date()) -> String {
    let parts = day.rawValue.split(separator: "-").compactMap { Int($0) }
    guard parts.count == 3 else { return "" }
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = TimeZone(identifier: "UTC")!
    guard let date = calendar.date(from: DateComponents(year: parts[0], month: parts[1], day: parts[2])) else { return "" }
    guard calendar.component(.month, from: date) == parts[1], calendar.component(.day, from: date) == parts[2] else { return "" }
    let limit = calendar.date(byAdding: .month, value: 11, to: calendar.startOfDay(for: today)) ?? today
    let words = DateFormatter()
    words.calendar = calendar
    words.timeZone = calendar.timeZone
    words.locale = Locale(identifier: "\(language.isEmpty || language == "en" ? "en_GB" : language)@numbers=\(Speaking.digits)")
    words.setLocalizedDateFormatFromTemplate(template == "dMMMM" && date > limit ? "dMMMMy" : template)
    return words.string(from: date)
}

extension View {
    /// Takes this part from a reader's reach while something stands over it. Saying `false` outright
    /// to `accessibilityHidden` gives back what the parts inside have taken out themselves, so a
    /// shade or a picture was read as an empty stop (measured on 26.7, 2026-12-29).
    @ViewBuilder
    func unread(_ covered: Bool) -> some View {
        if #available(iOS 18.0, tvOS 18.0, *) {
            accessibilityHidden(true, isEnabled: covered)
        } else {
            accessibilityHidden(covered)
        }
    }
}
