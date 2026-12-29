import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The line of the film: how much is behind and how much is left, with a point to draw it by. While
/// it is drawn, the time under the finger stands over it.
struct Timeline: View {
    let shell: Shell
    let seen: Seen
    @Binding var woke: Int
    @Binding var dragging: Bool
    @Binding var scrubMs: Double
    let position: String

    var body: some View {
        let length = Double(max(seen.lengthMs, 0))
        let at = dragging ? scrubMs : Double(seen.positionMs)
        let part = length > 0 ? min(max(at / length, 0), 1) : 0

        GeometryReader { room in
            let wide = room.size.width
            ZStack(alignment: .leading) {
                Capsule().fill(Color.white.opacity(0.35)).frame(height: dragging ? 6 : 4)
                Capsule().fill(Accent).frame(width: max(0, wide * part), height: dragging ? 6 : 4)
                if length > 0 {
                    Circle()
                        .fill(Accent)
                        .frame(width: dragging ? 22 : 16, height: dragging ? 22 : 16)
                        .offset(x: wide * part - (dragging ? 11 : 8))
                }
            }
            .frame(width: wide, height: room.size.height)
            .overlay {
                if dragging {
                    Text(phoneClock(Int64(scrubMs)))
                        .brand(17, 700)
                        .foregroundStyle(.white)
                        .monospacedDigit()
                        .padding(.horizontal, 10)
                        .padding(.vertical, 5)
                        .background(.black.opacity(0.75), in: RoundedRectangle(cornerRadius: Corner.chip))
                        .fixedSize()
                        .position(x: min(max(wide * part, 40), max(40, wide - 40)), y: -16)
                }
            }
            .contentShape(Rectangle())
            .animation(.easeOut(duration: 0.15), value: dragging)
            #if !os(tvOS)
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { drag in
                        guard length > 0 else { return }
                        if !dragging {
                            dragging = true
                            woke += 1
                        }
                        scrubMs = min(max(drag.location.x / max(wide, 1), 0), 1) * length
                    }
                    .onEnded { _ in
                        guard dragging else { return }
                        shell.act(.seek(ActionSeek(toMs: max(0, Int(scrubMs.rounded())))))
                        dragging = false
                        woke += 1
                    }
            )
            #endif
        }
        .frame(height: 44)
        .accessibilityRepresentation {
            Color.clear
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(position)
                .accessibilityValue(position)
                .accessibilityAdjustableAction { direction in
                    guard seen.lengthMs > 0 else { return }
                    woke += 1
                    let target = direction == .increment
                        ? seekForwardTarget(seen.positionMs, lengthMs: seen.lengthMs)
                        : seekBackTarget(seen.positionMs)
                    shell.act(.seek(ActionSeek(toMs: target)))
                }
        }
    }
}
