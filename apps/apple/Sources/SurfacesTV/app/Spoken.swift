import SurfacesShared
import SwiftUI

/// The shared `says` gathers a view's children, which makes no element at all when every one of
/// them is a picture: a picture key, a face or an icon is then gone from what is read. A television
/// presses through the remote, so there is no button action here that gathering would keep.
extension View {
    /// `label` from `strings/` or the catalogue; with none, the words the part draws.
    @ViewBuilder
    func spoken(_ label: String) -> some View {
        if label.isEmpty {
            saysItsWords()
        } else {
            accessibilityElement(children: .ignore)
                .accessibilityLabel(label)
                .accessibilityAddTraits(.isButton)
        }
    }

    /// The same, for a part the remote can stop on.
    func spoken(_ label: String, on: Bool) -> some View {
        spoken(label).accessibilityAddTraits(on ? [.isSelected] : [])
    }

    /// The same, for a part that stands one of two ways.
    func spoken(_ label: String, state: String) -> some View {
        spoken(label).accessibilityValue(state)
    }
}
