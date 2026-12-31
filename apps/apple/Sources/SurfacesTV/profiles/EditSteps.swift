import Contract
import Ports
import SwiftUI

/// A small pill low on the left of a page, for Done or Cancel.
struct LowPill: View {
    let word: String
    let on: Bool
    let top: CGFloat

    var body: some View {
        Text(word)
            .brand(30, 700)
            .foregroundStyle(on ? Back : .white)
            .frame(width: 224.ref, height: 61.ref)
            .background(on ? Color.white : Color.white.opacity(0.16), in: Capsule())
            // Draws its own word, and the white plate that says the remote is on it cannot be seen.
            .saysItsWords(on: on)
            .offset(x: subEdge.ref, y: top.ref)
    }
}

/// What this profile may watch. The server holds the rule, and this only says it.
struct AgeNote: View {
    let seen: Seen
    let person: Profile
    let limit: String
    var top: CGFloat = 690

    var body: some View {
        let key = person.kids ? "kids" : limit
        let chip = seen.words["profile.age.\(key)"] ?? seen.say("profile.age.limit").fill("age", limit)
        let line = seen.words["profile.age.\(key).help"] ?? seen.say("profile.age.limit.help")
        ZStack(alignment: .topLeading) {
            Text(chip).brand(24, 700).foregroundStyle(.white)
                .padding(.horizontal, 10.ref)
                .background(Color.white.opacity(0.2), in: shapeOf(Round.chip))
                .offset(x: 157.ref, y: top.ref)
            Text(line).brand(30).foregroundStyle(.white)
                .frame(width: 900.ref, alignment: .leading)
                .offset(x: 157.ref, y: (top + 48).ref)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}

/// The first page: what can be changed.
struct EditMenu: View {
    let pictures: Pictures
    let seen: Seen
    let person: Profile
    let limit: String
    let language: String?
    /// Whether the server offers sets of pictures to choose a face from.
    let sets: Bool
    let at: Int
    let refused: String?
    let forget: () -> Void
    let move: (Int) -> Void
    let open: (EditStep) -> Void
    let leave: () -> Void
    @State private var asking = false
    @State private var askAt = 1

    var body: some View {
        var lines: [(EditStep, MenuLine)] = [(.name, MenuLine(word: seen.say("profile.name"), icon: "icon_person"))]
        if sets { lines.append((.icon, MenuLine(word: seen.say("profile.icon"), icon: "icon_face"))) }
        lines.append((.language, MenuLine(word: seen.say("profile.language"), icon: "icon_language")))
        lines.append((.lock, MenuLine(
            word: seen.say(person.hasPin_p ? "profile.lock.remove" : "profile.lock"),
            icon: person.hasPin_p ? "icon_lock_open" : "icon_locked"
        )))
        if !person.main { lines.append((.delete, MenuLine(word: seen.say("profile.delete")))) }
        let askLines = [MenuLine(word: seen.say("profile.delete")), MenuLine(word: seen.say("common.cancel"))]

        return ZStack(alignment: .topLeading) {
            PageHead(title: seen.say("profile.edit"), help: refused ?? seen.say(asking ? "profile.delete.ask" : "profile.edit.help"))
            if asking {
                Menu(lines: askLines, focus: askAt).offset(x: (subEdge - menuWords).ref, y: 397.ref)
            } else {
                Menu(lines: lines.map(\.1), focus: at).offset(x: subEdge.ref, y: 397.ref)
                AgeNote(seen: seen, person: person, limit: limit, top: lines.count > 4 ? 750 : 690)
                LowPill(word: seen.say("common.done"), on: at == lines.count, top: 897)
            }
            ProfileCard(pictures: pictures, person: person, server: seen.server, name: { CardName(name: person.name) }, under: language)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        // What the remote is on: a line of the menu, the Done pill past its end, or one of the two
        // answers to the delete question. Every word is one the screen already draws.
        .remote(
            says: sayBoth(refused, asking
                ? (askLines[safe: askAt]?.word ?? "")
                : (lines[safe: at]?.1.word ?? seen.say("common.done")))
        ) { word in
            if asking {
                switch word {
                case .up: if askAt > 0 { askAt -= 1 }
                case .down: if askAt < askLines.count - 1 { askAt += 1 }
                case .ok: if askAt == 0 { open(.delete) } else { asking = false; forget() }
                case .back, .left: asking = false; forget()
                default: return false
                }
                return true
            }
            switch word {
            case .up: if at > 0 { move(at - 1) }
            case .down: if at < lines.count { move(at + 1) }
            case .ok:
                switch lines[safe: at]?.0 {
                case nil: leave()
                case .delete?: asking = true; askAt = 1
                case let chosen?: open(chosen)
                }
            // The menu is the left edge of the page: Left goes back, as Back does.
            case .back, .left: leave()
            default: return false
            }
            return true
        }
    }
}

/// The keyboard, with the name growing under the picture.
struct EditName: View {
    let pictures: Pictures
    let seen: Seen
    let person: Profile
    let refused: String?
    let finish: (String?) -> Void
    @State private var keys: KeyboardState

    init(
        pictures: Pictures,
        seen: Seen,
        person: Profile,
        refused: String?,
        finish: @escaping (String?) -> Void
    ) {
        self.pictures = pictures
        self.seen = seen
        self.person = person
        self.refused = refused
        self.finish = finish
        _keys = State(initialValue: KeyboardState(person.name))
    }

    var body: some View {
        let cancel = seen.say("common.cancel")
        let done = seen.say("common.done")
        return ZStack(alignment: .topLeading) {
            PageHead(title: seen.say("profile.edit"), help: seen.say("profile.name.help"))
            Keyboard(state: keys, cancel: cancel, done: done, words: seen.words)
                .offset(x: subEdge.ref, y: 302.ref)
            ProfileCard(pictures: pictures, person: person, server: seen.server, name: {
                // The name as it is being typed, with a caret after it. The caret is a bar three
                // points wide and draws nothing, so the name is read on its own.
                HStack(spacing: 3.ref) {
                    CardName(name: keys.text)
                    Rectangle().fill(.white).frame(width: 3.ref, height: 44.ref)
                }
            }, under: refused)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        // The keyboard says which of its keys the remote is on; it is the part that knows.
        .remote(says: sayBoth(refused, keys.hereIs(cancel, done, seen.words))) { keys.press($0, cancel, done, finish) }
    }
}

/// Rows of pictures by theme.
struct EditIcon: View {
    let pictures: Pictures
    let seen: Seen
    let person: Profile
    let rows: [PictureRow]
    let refused: String?
    let finish: (String?) -> Void
    @State private var focus = PictureFocus()

    var body: some View {
        let grid = PictureRows(
            pictures: pictures, rows: rows, focus: focus, server: seen.server,
            pattern: seen.say("say.avatar_in_set")
        )
        return ZStack(alignment: .topLeading) {
            grid
            PageHead(title: seen.say("profile.edit"), help: refused ?? seen.say("profile.icon.help"))
            ProfileCorner(pictures: pictures, person: person, server: seen.server)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        // The rows work out which picture the remote is on; they are the part that knows.
        .remote(says: sayBoth(refused, grid.hereIs())) { word in
            switch word {
            case .ok: finish(focus.chosen(rows))
            case .back: finish(nil)
            default: _ = focus.press(word, rows)
            }
            return true
        }
    }
}

/// Every language this server has words for. `heading` is the key of the line that opened the page.
struct EditLanguage: View {
    let seen: Seen
    let list: [Language]
    let current: String?
    var refused: String?
    var heading = "profile.language"
    let finish: (String?) -> Void
    @State private var at: Int?

    var body: some View {
        let ticked = max(0, list.firstIndex(where: { $0.code == current }) ?? 0)
        let at = self.at ?? ticked
        let cancelAt = list.count
        ZStack(alignment: .topLeading) {
            PageHead(title: seen.say(heading), help: refused ?? seen.say("profile.language.help"))
            TickGrid(words: list.map(\.name), ticked: ticked, focus: at, chosenWord: seen.say("say.chosen"))
            LowPill(word: seen.say("common.cancel"), on: at == cancelAt, top: 900)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        // What the remote is on: a language in the grid, or Cancel past its end. A language's name
        // is written in its own language and comes from the server, so it needs no key; the grid
        // also says which one is ticked now, which is a different thing from where the remote is.
        .remote(
            says: sayBoth(refused, at == cancelAt
                ? seen.say("common.cancel")
                : sayBoth(list[safe: at]?.name, at == ticked ? seen.say("say.chosen") : nil))
        ) { word in
            var next = at
            switch word {
            case .up:
                if at == cancelAt { next = min(gridLines, list.count) - 1 }
                else if at % gridLines > 0 { next -= 1 }
            case .down:
                if at == cancelAt { break }
                if at % gridLines == gridLines - 1 || at == list.count - 1 { next = cancelAt } else { next += 1 }
            // Left from the first column, or from Cancel, leaves the languages unchanged.
            case .left:
                if at != cancelAt && at >= gridLines { next -= gridLines } else { finish(nil); return true }
            case .right: if at != cancelAt && at + gridLines <= list.count - 1 { next += gridLines }
            case .ok: finish(list[safe: at]?.code)
            case .back: finish(nil)
            }
            self.at = next
            return true
        }
    }
}
