// How this family reads a picture, and the one file of it that may fetch one.
import Foundation
import ImageIO
import Ports
#if canImport(UIKit)
import UIKit
public typealias PlatformImage = UIImage
#elseif canImport(AppKit)
import AppKit
public typealias PlatformImage = NSImage
#endif

/// The ``Pictures`` port over URLSession and ImageIO.
///
/// URLSession stays, because the loader was never what was missing: what was missing was a
/// boundary. Before this, `SurfacesShared/Art.swift`, `SurfacesTV/browse/HeroCard.swift`,
/// `SurfacesPhone/profiles/Gate.swift` and `SurfacesPhone/browse/Notifications.swift` each drew
/// through SwiftUI's `AsyncImage`, which fetches the address itself inside the toolkit, and the ring
/// check's ban on the word `URLSession` passed every run because no surface ever typed it
/// (`notes/216`). The port is the permanent part: it outlives the toolkit the surfaces are written
/// in, so a UIKit rewrite has a boundary to aim at rather than this hole to reproduce.
///
/// Two things that lived in a surface live here now, because they were always this side of the line:
///
/// * The cache of pictures already drawn, which was `Pictures.now` / `Pictures.keep` inside
///   `Art.swift`. A picture cache is an adapter's business - what it costs in memory is a fact about
///   the device, not about the screen that drew it.
/// * The disk and memory budget for the fetch, which both entry points set on `URLCache.shared`
///   before anything drew. Shared state set up next to `@main` is the same seam by another name: it
///   is given to this session alone, and a build that does not construct this class now gets no
///   pictures at all rather than pictures through somebody else's cache.
public final class UrlPictures: Pictures, @unchecked Sendable {
    /// The picture host sends WebP, about a third smaller, to those who say they read it.
    static let formats = "image/webp,image/*;q=0.9,*/*;q=0.5"

    let session: URLSession
    private let most: Int
    private let decodedBytes: Int
    private let decodes = OperationQueue()
    private let decoder: @Sendable (Data, Want) -> PlatformImage?

    private let lock = NSLock()
    private var pictures: [Want: Kept] = [:]
    private var heldBytes = 0

    private struct Kept {
        let image: PlatformImage
        let bytes: Int
    }
    private var order: [Want] = []
    private var flights: [Want: Flight] = [:]

    // The adapter lock guards the task and its listeners. The flight's identity also lets us
    // discard a result that arrives after every listener has left and another read has begun.
    private final class Flight: @unchecked Sendable {
        var task: URLSessionDataTask?
        var listeners: [UUID: @Sendable (Ports.Picture) -> Void] = [:]
    }

    /// - Parameters:
    ///   - memoryBytes: what the fetch keeps in memory, encoded. 64 MB, which is what both entry
    ///     points asked `URLCache.shared` for before this class existed.
    ///   - diskBytes: what it keeps between runs, encoded. 512 MB, the same way.
    ///   - most: how many decoded pictures are held.
    ///   - decodedBytes: the separate budget for decoded bitmaps. Large artwork takes more of it
    ///     than a poster, so the count alone cannot bound the memory kept between screens.
    public convenience init(memoryBytes: Int = 64 << 20, diskBytes: Int = 512 << 20, most: Int = 400,
                            decodedBytes: Int = 96 << 20) {
        self.init(memoryBytes: memoryBytes, diskBytes: diskBytes, most: most, decodedBytes: decodedBytes) {
            UrlPictures.decode($0, $1)
        }
    }

    init(memoryBytes: Int = 64 << 20, diskBytes: Int = 512 << 20, most: Int = 400, decodedBytes: Int = 96 << 20,
         decoder: @escaping @Sendable (Data, Want) -> PlatformImage?) {
        self.decoder = decoder
        self.decodedBytes = decodedBytes
        decodes.maxConcurrentOperationCount = 4
        decodes.qualityOfService = .userInitiated
        let config = URLSessionConfiguration.default
        config.urlCache = URLCache(memoryCapacity: memoryBytes, diskCapacity: diskBytes, directory: nil)
        config.requestCachePolicy = .returnCacheDataElseLoad
        config.httpAdditionalHeaders = ["Accept": Self.formats]
        self.session = URLSession(configuration: config)
        self.most = most
    }

    public func kept(_ want: Want) -> Ports.Picture? {
        remembered(want).map { .painted($0) }
    }

    /// The sizes a picture is ever held at.
    ///
    /// Every box a draw site asks for is taken up to the next rung and the picture is held under
    /// that rung, so two tiles eight points apart share one entry instead of holding the same
    /// poster twice. Extra rungs from 480 pixels up keep wide tiles and heroes closer to their
    /// drawn size. A display box above the last rung still limits the decoded bitmap.
    static let rungs = [128, 180, 256, 360, 480, 512, 640, 720, 960, 1024, 1280, 1440, 1920, 2048]

    /// The rung a box is held at. 0 is the picture's own size, and it stays its own largest entry.
    static func rung(_ box: Int) -> Int {
        guard box > 0 else { return 0 }
        return rungs.first { box <= $0 } ?? box
    }

    /// The one want a picture is filed under.
    ///
    /// Two things are folded out of the key here, and both are facts about this adapter rather than
    /// about the port:
    ///
    /// * The box becomes its rung, so near sizes share an entry (above).
    /// * `pixels` goes, because it does not change the bytes this adapter produces: every picture
    ///   it hands over is already backed by pixels a caller may read. Before this, a billboard read
    ///   for its tint (`pixels: true`) and the same billboard drawn beside it (`pixels: false`)
    ///   were two keys, so the card decoded its artwork twice and held both - the opposite of what
    ///   the comment at each of those two call sites claimed.
    ///
    /// The shorter side goes with them: the decode takes the longer side (``decode(_:_:)``), so a
    /// box of 360 by 200 and one of 360 by 300 are one picture, and it is this one.
    static func key(_ want: Want) -> Want {
        let side = rung(max(want.wide, want.high))
        return Want(url: want.url, wide: side, high: side)
    }

    public func fetch(_ want: Want, done: @escaping (Ports.Picture) -> Void) -> Stop {
        load(want, priority: URLSessionTask.defaultPriority, done: done)
    }

    private func load(_ want: Want, priority: Float, done: @escaping (Ports.Picture) -> Void) -> Stop {
        let once = Once()
        // Claim delivery on main, so cancellation also wins while an answer is in transit.
        @Sendable func deliver(_ result: Ports.Picture) {
            once.deliver(result, to: done)
        }
        let key = Self.key(want)
        let id = UUID()
        lock.lock()
        if let picture = pictures[key]?.image {
            lock.unlock()
            deliver(.painted(picture))
            return Stop { once.close() }
        }
        if let flight = flights[key] {
            if let task = flight.task, priority > task.priority {
                task.priority = priority
            }
            flight.listeners[id] = deliver
            lock.unlock()
        } else {
            guard let address = URL(string: want.url), address.scheme != nil else {
                lock.unlock()
                deliver(.unpainted(reason: "bad_url"))
                return Stop { once.close() }
            }
            let flight = Flight()
            flight.listeners[id] = deliver
            let task = session.dataTask(with: address) { [self, weak flight] data, response, error in
                guard let flight else { return }
                self.received(data, response, error, key: key, flight: flight)
            }
            task.priority = priority
            flight.task = task
            flights[key] = flight
            lock.unlock()
            task.resume()
        }
        return Stop { [weak self] in
            once.close()
            self?.cancel(key, listener: id)
        }
    }

    private func received(_ data: Data?, _ response: URLResponse?, _ error: Error?, key: Want, flight: Flight) {
        if let error {
            finish(key, flight, .unpainted(reason: (error as? URLError)?.code == .timedOut ? "timeout" : "offline"))
        } else if let http = response as? HTTPURLResponse, !(200...299).contains(http.statusCode) {
            finish(key, flight, .unpainted(reason: "status_\(http.statusCode)"))
        } else if let data {
            // Keep ImageIO off the serial session callback queue. One job feeds every live
            // listener at this rung, even when a visible tile joins its prefetch mid-decode.
            decodes.addOperation { [self, weak flight] in
                guard let flight else { return }
                let result = self.decoder(data, key).map { Ports.Picture.painted($0) }
                self.finish(key, flight, result ?? .unpainted(reason: "not_a_picture"))
            }
        } else {
            finish(key, flight, .unpainted(reason: "not_a_picture"))
        }
    }

    private func finish(_ key: Want, _ flight: Flight, _ result: Ports.Picture) {
        let kept: Kept?
        if case .painted(let held) = result, let image = held as? PlatformImage {
            kept = Kept(image: image, bytes: Self.cost(image))
        } else {
            kept = nil
        }
        lock.lock()
        guard flights[key] === flight else {
            lock.unlock()
            return
        }
        flights.removeValue(forKey: key)
        if let kept { rememberLocked(key, kept) }
        let listeners = flight.listeners.values
        lock.unlock()
        for deliver in listeners { deliver(result) }
    }

    private func cancel(_ key: Want, listener: UUID) {
        lock.lock()
        let flight = flights[key]
        let removed = flight?.listeners.removeValue(forKey: listener)
        let task = removed != nil && flight?.listeners.isEmpty == true
            ? flights.removeValue(forKey: key)?.task
            : nil
        lock.unlock()
        task?.cancel()
    }

    public func warm(_ want: Want, done: @escaping () -> Void) {
        _ = load(want, priority: URLSessionTask.lowPriority) { _ in done() }
    }

    /// Bytes into a picture.
    ///
    /// A box of 0 by 0 is the picture's own size. Given a box, ImageIO decodes the nearest sample
    /// size down to it instead of the whole frame, so a poster drawn in a 120 pt tile does not sit
    /// in memory at 1000 by 1500. The largest side
    /// of the box is what is asked for: the shape is the picture's and the box's shorter side would
    /// decode a picture too small to fill it.
    static func decode(_ data: Data, _ want: Want) -> PlatformImage? {
        let box = max(want.wide, want.high)
        guard box > 0, let source = CGImageSourceCreateWithData(data as CFData, nil) else {
            return PlatformImage(data: data)
        }
        let asked: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: box,
        ]
        guard let smaller = CGImageSourceCreateThumbnailAtIndex(source, 0, asked as CFDictionary) else {
            return PlatformImage(data: data)
        }
        #if canImport(UIKit)
        return UIImage(cgImage: smaller)
        #elseif canImport(AppKit)
        return NSImage(cgImage: smaller, size: NSSize(width: smaller.width, height: smaller.height))
        #endif
    }

    func remembered(_ want: Want) -> PlatformImage? {
        lock.lock()
        defer { lock.unlock() }
        return pictures[Self.key(want)]?.image
    }

    /// The bitmap backing this image, excluding copies held by a view that's still showing it.
    private static func cost(_ image: PlatformImage) -> Int {
        #if canImport(UIKit)
        guard let bitmap = image.cgImage else { return 0 }
        return bitmap.bytesPerRow * bitmap.height
        #elseif canImport(AppKit)
        guard let bitmap = image.cgImage(forProposedRect: nil, context: nil, hints: nil) else { return 0 }
        return bitmap.bytesPerRow * bitmap.height
        #endif
    }

    func remember(_ want: Want, _ picture: PlatformImage) {
        let key = Self.key(want)
        let kept = Kept(image: picture, bytes: Self.cost(picture))
        lock.lock()
        defer { lock.unlock() }
        rememberLocked(key, kept)
    }

    private func rememberLocked(_ key: Want, _ kept: Kept) {
        guard most > 0, decodedBytes > 0, kept.bytes <= decodedBytes else { return }
        if let previous = pictures.removeValue(forKey: key) {
            heldBytes -= previous.bytes
            order.removeAll { $0 == key }
        }
        while order.count >= most || heldBytes > decodedBytes - kept.bytes {
            let oldest = order.removeFirst()
            heldBytes -= pictures.removeValue(forKey: oldest)?.bytes ?? 0
        }
        order.append(key)
        pictures[key] = kept
        heldBytes += kept.bytes
    }
}

/// One answer, once. A stopped read closes it and the task's own cancellation error is dropped.
private final class Once: @unchecked Sendable {
    private let lock = NSLock()
    private var spent = false

    func deliver(_ result: Ports.Picture, to done: @escaping (Ports.Picture) -> Void) {
        DispatchQueue.main.async { if self.raise() { done(result) } }
    }

    private func raise() -> Bool {
        lock.lock()
        defer { lock.unlock() }
        if spent { return false }
        spent = true
        return true
    }

    func close() {
        lock.lock()
        spent = true
        lock.unlock()
    }
}
