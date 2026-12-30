import Contract
import CryptoKit
import Foundation
import Ports

/// Media files in this app's own folder, each under the hash of its key. It checks the size and the
/// digest before a file counts as whole, and never lets one past its end be played.
final class KeptFiles: @unchecked Sendable {
    /// What is known of a file, from the order it came with.
    struct Order: Codable, Equatable {
        var key: String
        var url: String
        var bytes: Int64
        var sha256: String
        var expiresAtMs: Int64
        var wifiOnly: Bool

        init(_ key: String, _ file: TransferFile) {
            self.key = key
            url = file.url
            bytes = Int64(clamping: file.totalBytes)
            sha256 = file.sha256
            expiresAtMs = Int64(clamping: file.expiresAtMs)
            wifiOnly = file.wifiOnly
        }

        func sameFile(_ other: Order) -> Bool { sha256 == other.sha256 && bytes == other.bytes }
    }

    static let maxFile: Int64 = 8 << 30
    static let maxAll: Int64 = 20 << 30
    /// Left for the rest of the device.
    static let keepFree: Int64 = 200 << 20
    /// A paused film waits this long for the rest of it, and one past its end for a later one.
    static let staleMs: Int64 = 30 * 24 * 60 * 60 * 1000

    let folder: URL
    private let now: () -> Int64
    private let room: () -> (free: Int64, total: Int64)
    private let lock = NSLock()
    /// The size and the time of change a digest was last read at, so a file is not read twice.
    private var checked: [String: String] = [:]
    private let files = FileManager.default

    init(
        folder: URL,
        now: @escaping () -> Int64 = { Int64(Date().timeIntervalSince1970 * 1000) },
        room: (() -> (free: Int64, total: Int64))? = nil
    ) {
        self.folder = folder
        self.now = now
        self.room = room ?? { KeptFiles.room(folder) }
        try? files.createDirectory(at: folder, withIntermediateDirectories: true)
        // These can be fetched again, and a copy of them in a backup would be a second one.
        var here = folder
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? here.setResourceValues(values)
    }

    private static func room(_ folder: URL) -> (free: Int64, total: Int64) {
        #if os(tvOS)
        // A television has no reading of the room that could be cleared for something important.
        let found = try? folder.resourceValues(forKeys: [.volumeAvailableCapacityKey, .volumeTotalCapacityKey])
        return (Int64(found?.volumeAvailableCapacity ?? 0), Int64(found?.volumeTotalCapacity ?? 0))
        #else
        let keys: Set<URLResourceKey> = [.volumeAvailableCapacityForImportantUsageKey, .volumeTotalCapacityKey]
        let found = try? folder.resourceValues(forKeys: keys)
        return (found?.volumeAvailableCapacityForImportantUsage ?? 0, Int64(found?.volumeTotalCapacity ?? 0))
        #endif
    }

    /// Whether an order is one this device can take at all: `nil` when it is.
    func refusal(_ order: Order, others: [Order] = []) -> TransferState? {
        guard order.bytes > 0, order.sha256.count == 64, order.sha256.allSatisfy({ $0.isHexDigit && !$0.isUppercase }),
              let url = URLComponents(string: order.url), url.scheme?.lowercased() == "https", url.user == nil else { return .failed }
        guard now() < order.expiresAtMs else { return .stale }
        let need = others.reduce(order.bytes) { $0 + $1.bytes }
        guard order.bytes <= Self.maxFile, used() + need <= Self.maxAll, need <= room().free - Self.keepFree else { return .noRoom }
        return nil
    }

    /// Gives a file that is already whole its new end, with no network. False when there is none.
    func renew(_ order: Order) -> Bool {
        lock.lock()
        defer { lock.unlock() }
        guard now() < order.expiresAtMs, let held = kept(order.key), held.sameFile(order), whole(held) else { return false }
        return write(order, "meta")
    }

    /// Takes a file that came, once it is proved to be the one the order promised.
    func take(_ came: URL, _ order: Order) -> TransferState {
        lock.lock()
        defer { lock.unlock() }
        guard size(came) == order.bytes, digest(came) == order.sha256 else {
            try? files.removeItem(at: came)
            return .failed
        }
        guard now() < order.expiresAtMs else { return .stale }
        // The old facts go first, so a crash cannot pair them with the new bytes.
        try? files.removeItem(at: at(order.key, "meta"))
        try? files.removeItem(at: at(order.key, "mp4"))
        do {
            try files.moveItem(at: came, to: at(order.key, "mp4"))
        } catch {
            return room().free < Self.keepFree ? .noRoom : .failed
        }
        guard write(order, "meta") else { return .failed }
        checked[order.key] = stamp(at(order.key, "mp4"))
        forget(order.key, ["order", "resume"])
        return .done
    }

    /// The address of a whole file that may still be played.
    func ready(_ key: String) -> URL? {
        lock.lock()
        defer { lock.unlock() }
        guard let held = kept(key), held.expiresAtMs > now() else { return nil }
        guard whole(held) else {
            forget(key, ["mp4", "meta"])
            return nil
        }
        return at(key, "mp4")
    }

    func remove(_ key: String) {
        lock.lock()
        defer { lock.unlock() }
        checked[key] = nil
        forget(key, ["mp4", "meta", "order", "resume"])
    }

    /// The whole files, and nothing that has been over for a month.
    func wholes() -> [Order] {
        lock.lock()
        defer { lock.unlock() }
        return all("meta").filter { held in
            if held.expiresAtMs + Self.staleMs > now(), size(at(held.key, "mp4")) == held.bytes { return true }
            forget(held.key, ["mp4", "meta"])
            return false
        }
    }

    // What is on its way.

    func began(_ order: Order) { _ = write(order, "order") }
    func order(_ key: String) -> Order? { read(at(key, "order")) }

    /// Keeps where a stopped download can go on from.
    func rest(_ key: String, _ data: Data?) {
        guard let data else { return }
        try? data.write(to: at(key, "resume"), options: .atomic)
    }

    /// Where an earlier try of this same file stopped. It names its own address, so it is worth
    /// nothing once the address is another.
    func resume(_ order: Order) -> Data? {
        guard let before = self.order(order.key), before.sameFile(order), before.url == order.url else {
            forget(order.key, ["resume"])
            return nil
        }
        let data = try? Data(contentsOf: at(order.key, "resume"))
        forget(order.key, ["resume"])
        return data
    }

    /// A place for bytes that came and are not proved yet.
    func landing(_ key: String) -> URL { at(key, "part") }

    func used() -> Int64 {
        let found = (try? files.contentsOfDirectory(at: folder, includingPropertiesForKeys: [.fileSizeKey])) ?? []
        return found.reduce(0) { $0 + (size($1) ?? 0) }
    }

    func storage(moving: Int64) -> Storage {
        let room = room()
        return Storage(used: used() + moving, free: room.free, total: room.total)
    }

    // Files.

    private func at(_ key: String, _ kind: String) -> URL {
        let name = SHA256.hash(data: Data(key.utf8)).map { String(format: "%02x", $0) }.joined()
        return folder.appendingPathComponent(name).appendingPathExtension(kind)
    }

    private func forget(_ key: String, _ kinds: [String]) {
        for kind in kinds { try? files.removeItem(at: at(key, kind)) }
    }

    private func read(_ file: URL) -> Order? {
        guard let data = try? Data(contentsOf: file) else { return nil }
        return try? JSONDecoder().decode(Order.self, from: data)
    }

    private func write(_ order: Order, _ kind: String) -> Bool {
        guard let data = try? JSONEncoder().encode(order) else { return false }
        return (try? data.write(to: at(order.key, kind), options: .atomic)) != nil
    }

    private func all(_ kind: String) -> [Order] {
        let found = (try? files.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)) ?? []
        return found.filter { $0.pathExtension == kind }.compactMap(read)
    }

    private func kept(_ key: String) -> Order? {
        guard let held = read(at(key, "meta")), held.key == key else { return nil }
        return held
    }

    private func whole(_ held: Order) -> Bool {
        let file = at(held.key, "mp4")
        guard size(file) == held.bytes else { return false }
        let mark = stamp(file)
        if checked[held.key] == mark { return true }
        guard digest(file) == held.sha256 else { return false }
        checked[held.key] = mark
        return true
    }

    private func size(_ file: URL) -> Int64? {
        (try? files.attributesOfItem(atPath: file.path))?[.size] as? Int64
    }

    private func stamp(_ file: URL) -> String {
        let found = try? files.attributesOfItem(atPath: file.path)
        let at = (found?[.modificationDate] as? Date)?.timeIntervalSince1970 ?? 0
        return "\(found?[.size] as? Int64 ?? 0) \(at)"
    }

    private func digest(_ file: URL) -> String? {
        guard let read = try? FileHandle(forReadingFrom: file) else { return nil }
        defer { try? read.close() }
        var hash = SHA256()
        while let part = try? read.read(upToCount: 1 << 20), !part.isEmpty { hash.update(data: part) }
        return hash.finalize().map { String(format: "%02x", $0) }.joined()
    }
}
