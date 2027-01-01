import Contract
import Foundation
import Ports

/// A place for downloads that moves nothing: it keeps what it was asked and says what it is told.
public final class Room: Downloads, @unchecked Sendable {
    public var bytes = Storage(used: 3_100_000_000, free: 32_000_000_000, total: 128_000_000_000)
    /// Whether a file asked for plays.
    public var plays = true
    public private(set) var played: [String] = []

    /// How many times the film over the app was taken away.
    public private(set) var stopped = 0

    public init() {}

    public func listen(_ say: @escaping @Sendable (String, TransferState, Int64?) -> Void) {}
    public func start(_ key: String, _ file: TransferFile) {}
    public func pause(_ key: String) {}
    public func remove(_ key: String) {}
    public func ready(_ key: String) async -> URL? { nil }
    public func storage() async -> Storage { bytes }
    @MainActor public func play(_ key: String) async -> Bool {
        played.append(key)
        return plays
    }
    @MainActor public func stopPlaying() { stopped += 1 }
}
