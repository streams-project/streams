import Contract
import Foundation

/// Bytes the downloads take on this device, bytes it has left, and all it can hold.
public struct Storage: Sendable, Equatable {
    public let used: Int64
    public let free: Int64
    public let total: Int64

    public init(used: Int64, free: Int64, total: Int64) {
        self.used = used
        self.free = free
        self.total = total
    }
}

/// Moves files to this device, one after another, and keeps them until it is told to remove them.
/// It knows no rules: what may be kept, and until when, comes with each order. A key names a file.
public protocol Downloads: AnyObject, Sendable {
    /// Says how every file is doing: first the ones already here, then each as it changes. Any thread.
    func listen(_ say: @escaping @Sendable (_ key: String, _ state: TransferState, _ bytes: Int64?) -> Void)
    func start(_ key: String, _ file: TransferFile)
    /// Stops it and keeps what came.
    func pause(_ key: String)
    func remove(_ key: String)
    /// The address of a whole file that may still be played. It reads the file, so it takes a while.
    func ready(_ key: String) async -> URL?
    func storage() async -> Storage
    /// Plays a whole file over the app. False when there is none that may be played, or it cannot be.
    @MainActor func play(_ key: String) async -> Bool
    /// Takes away the film that `play` laid over the app, if one is there.
    @MainActor func stopPlaying()
}
