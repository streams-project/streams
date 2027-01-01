import Contract
import Ports
import SwiftUI

/// The pictures of a page of rows: the ones on it now, and the ones one more press would show.
///
/// A row's pictures used to be asked for when the remote reached it. On Android TV, which draws the
/// same page, that was 13 of them for the first press down: 0.4 s on a fast line and 2.6 s on a slow
/// one (emulator, 2027-01-01). Asked for one press early they are there when it comes. One press and
/// no more, so that what is read and never seen is at most one row.
struct Look: Equatable {
    private(set) var now: [Want] = []
    private(set) var next: [Want] = []
    /// The title on top, when the page opens on one.
    private(set) var lead: Tile?
    /// The title a press down puts the remote on.
    private(set) var below: TitleKey?

    /// `open` is the row drawn open, or nil while the title on top is. `known` is what has been read
    /// about a title, which may have a drawn name its tile has not.
    init(
        rows: [Contract.Section], open: Int?, inRow: Bool, lead: Tile?, scale: CGFloat,
        columnOf: (Int) -> Int, known: (TitleKey) -> [Contract.Image]
    ) {
        func posters(_ row: Int, _ places: ClosedRange<Int>) -> [Want] {
            let tiles = rows[safe: row]?.tiles ?? []
            return places.compactMap { tiles[safe: $0] }
                .compactMap { PictureKind.tall.request(in: $0.images, box: posterBox, scale: scale) }
        }
        func card(_ row: Int, _ at: Int) -> [Want] {
            guard let tile = rows[safe: row]?.tiles[safe: at] else { return [] }
            return [
                PictureKind.wide.request(in: tile.images, box: CGSize(width: openWide, height: openHigh), scale: scale),
                markWanted(tile.images + known(tile.title), openMark, scale),
            ].compactMap { $0 }
        }
        /// A row at the page's foot: the posters under `NextRow`.
        func foot(_ row: Int) -> [Want] {
            let at = columnOf(row)
            return posters(row, at - 1...at + nextPosters - 1)
        }

        let under = open.map { $0 + 1 } ?? 0
        var now: [Want] = []
        var next: [Want] = []
        if let open {
            let at = columnOf(open)
            now += card(open, at) + posters(open, at - 1...at + postersBeside)
        } else if let lead {
            self.lead = lead
            if let still = wide(lead.images), !still.isEmpty {
                now.append(wanted(still, CGSize(width: heroWide, height: heroHigh), scale))
            }
            now += [markWanted(lead.images + known(lead.title), heroMark, scale)].compactMap { $0 }
        }
        now += foot(under)

        let at = columnOf(under)
        below = rows[safe: under]?.tiles[safe: at]?.title
        next += card(under, at) + posters(under, at - 1...at + postersBeside) + foot(under + 1)
        if inRow, let open {
            let beside = columnOf(open) + 1
            next += card(open, beside) + posters(open, beside + postersBeside...beside + postersBeside)
        }

        var told: Set<Want> = []
        self.now = now.filter { told.insert($0).inserted }
        self.next = next.filter { told.insert($0).inserted }
    }
}

/// A title's drawn name, in the box it is drawn in.
func markWanted(_ images: [Contract.Image], _ box: CGSize, _ scale: CGFloat) -> Want? {
    logo(images).flatMap { $0.isEmpty ? nil : wanted($0, box, scale) }
}

/// The reads a page has out. One picture is read once, and one the remote has moved away from is
/// stopped; one it has moved onto is left alone, because the part that draws it is joining it.
@MainActor
final class Reads {
    private var open: [Want: Task<Void, Never>] = [:]
    /// The ones that are not coming, so that no move of the remote asks for them again.
    private var missing: Set<Want> = []

    func start(_ wants: [Want], _ pictures: Pictures) {
        for want in wants where open[want] == nil && !missing.contains(want) && pictures.kept(want) == nil {
            open[want] = Task { @MainActor [weak self] in
                let picture = await pictures.picture(want)
                if Task.isCancelled { return }
                if case .unpainted = picture { self?.missing.insert(want) }
                self?.open[want] = nil
            }
        }
    }

    /// Until every one of these is there, or given up.
    func wait(_ wants: [Want], _ pictures: Pictures) async {
        start(wants, pictures)
        for want in wants { await open[want]?.value }
    }

    func keep(_ wants: [Want]) {
        let still = Set(wants)
        for (want, read) in open where !still.contains(want) {
            read.cancel()
            open[want] = nil
        }
    }
}

/// How long the remote rests before the next press is read for, so that holding an arrow reads nothing.
let restMs: UInt64 = 120

private struct LookedKey: EnvironmentKey {
    static let defaultValue: @MainActor @Sendable () -> Void = {}
}

extension EnvironmentValues {
    /// Said by a page of rows once every picture it opens with is there.
    var looked: @MainActor @Sendable () -> Void {
        get { self[LookedKey.self] }
        set { self[LookedKey.self] = newValue }
    }
}
