import Contract
import Ports
import SwiftUI

let faceLarge: CGFloat = 194
private let faceSmall: CGFloat = 130
private let grow = 0.2

/// One profile in the column. The one in focus grows in place, with its name and the pencil.
///
/// Only the row in focus draws the name, so an unfocused row has nothing drawn on it a reader could
/// gather: the row carries the name itself. `lockedWord` is the padlock drawn under a locked
/// profile, said as the whole label because `say.profile_locked` already holds the name;
/// `pencilWord` is the pencil, which means this press edits rather than enters. Both come from
/// `strings/` and are given by the screen, which is the part that holds the words.
struct ProfileRow: View {
    let pictures: Pictures
    let person: Profile
    let on: Bool
    let pencil: Bool
    let server: String
    var pencilWord: String = ""
    var lockedWord: String = ""
    var kidsWord: String = ""
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let size = on ? faceLarge : faceSmall
        ZStack(alignment: .topLeading) {
            if on {
                Circle()
                    .fill(pencil ? Color.white : .clear)
                    .frame(width: 56.ref, height: 56.ref)
                    .overlay(Icon("icon_pencil", 30, tint: pencil ? Back : Muted))
                    .offset(x: 111.ref, y: 67.ref)
            }
            ZStack(alignment: .bottomTrailing) {
                Face(pictures, person, size, server)
                if person.kids, !kidsWord.isEmpty {
                    Text(kidsWord.uppercased())
                        .brand(on ? 18 : 14, 800)
                        .foregroundStyle(.white)
                        .lineLimit(1)
                        .padding(.horizontal, 8.ref)
                        .padding(.vertical, 2.ref)
                        .background(Color.black.opacity(0.72), in: shapeOf(Round.chip))
                        .padding(8.ref)
                        .decoration()
                }
            }
            .overlay(shapeOf(Round.face(size)).stroke(.white, lineWidth: on && !pencil ? 4.ref : 0))
            .offset(x: (on ? 193 : 225).ref)
            if on {
                HStack(spacing: 16.ref) {
                    Text(person.name).brand(40, 700).foregroundStyle(.white)
                        .lineLimit(2)
                        .minimumScaleFactor(0.75)
                    if person.hasPin_p { Icon("icon_locked", 32, tint: Muted) }
                }
                .frame(width: 300.ref, height: faceLarge.ref, alignment: .leading)
                .offset(x: 420.ref)
            }
        }
        .frame(width: 720.ref, height: size.ref, alignment: .topLeading)
        .animation(reduceMotion ? nil : glide(grow), value: on)
        // A padlock says a PIN is wanted; the pencil says this press edits rather than enters. Both
        // are pictures, and the second only appears on the row the remote is on, so which of the
        // two a press will do is the thing a person listening most needs told.
        .spoken(person.hasPin_p && !lockedWord.isEmpty ? lockedWord : person.name, on: on)
        .accessibilityValue(on && pencil ? pencilWord : "")
    }
}
