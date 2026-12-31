import Ports
import SurfacesShared
import SwiftUI

private let least = 1.4
private let most = 8.0
private let fade = 0.45

/// The brand's mark on the ground while the first page is being read, and then the page.
///
/// The television's opening flies the viewer through the mark. That is a full screen of motion
/// towards the eyes, which is the kind this device's guidance asks an app to avoid, so the mark
/// only arrives and clears here.
struct Opening: SwiftUI.View {
    let ready: Bool
    let over: () -> Void
    @State private var arrived = false
    @State private var held = false
    @Environment(\.accessibilityReduceMotion) private var still

    var body: some SwiftUI.View {
        ZStack {
            Back.ignoresSafeArea()
            Mark(130)
                .scaleEffect(arrived || still ? 1 : 0.86)
                .opacity(arrived ? 1 : 0)
        }
        .decoration()
        .task {
            withAnimation(.easeOut(duration: fade)) { arrived = true }
            try? await Task.sleep(nanoseconds: UInt64(least * 1e9))
            held = true
        }
        .task(id: ready && held) {
            if !(ready && held) { try? await Task.sleep(nanoseconds: UInt64(most * 1e9)) }
            guard !Task.isCancelled else { return }
            withAnimation(.easeOut(duration: fade)) { over() }
        }
    }
}

/// The mark and the name beside it, as they head the pages before anyone has signed in.
struct BrandLine: SwiftUI.View {
    let name: String
    let page: Page

    var body: some SwiftUI.View {
        HStack(spacing: 12) {
            Mark(page.of(58))
            Text(name).brand(page.of(44), 800).foregroundStyle(Ink)
        }
        .frame(minHeight: Reach.target)
        .accessibilityElement(children: .combine)
        .accessibilityHidden(name.isEmpty)
    }
}
