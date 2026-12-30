@testable import Adapters
import CoreGraphics
import Ports
import XCTest

final class PictureConcurrencyTests: XCTestCase {
    private final class Gate: @unchecked Sendable {
        private let lock = NSCondition()
        private var released = false
        private var active = 0
        private var calls = 0
        func enter() -> (Int, Int) {
            lock.lock()
            defer { lock.unlock() }
            active += 1
            calls += 1
            return (active, calls)
        }
        func waitForRelease() -> Bool {
            lock.lock()
            defer { lock.unlock() }
            let deadline = Date().addingTimeInterval(8)
            while !released {
                if !lock.wait(until: deadline) { return false }
            }
            return true
        }

        func release() {
            lock.lock()
            released = true
            lock.broadcast()
            lock.unlock()
        }

        func leave() {
            lock.lock()
            active -= 1
            lock.unlock()
        }
    }

    func testBoundedParallelDecodeCancellationAndCache() throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let wants = try (0..<8).map { index in
            let file = folder.appendingPathComponent(String(index))
            try Data([UInt8(index)]).write(to: file)
            return Want(url: file.absoluteString, wide: 100, high: 80)
        }
        let gate = Gate()
        let busy = expectation(description: "four simultaneous workers")
        let complete = expectation(description: "all live answers")
        complete.expectedFulfillmentCount = 7
        let pictures = UrlPictures { _, key in
            XCTAssertEqual(key.wide, 128)
            XCTAssertFalse(Thread.isMainThread)
            let (active, call) = gate.enter()
            defer { gate.leave() }
            XCTAssertLessThanOrEqual(active, 4)
            XCTAssertLessThanOrEqual(call, 8)
            if call == 4 { busy.fulfill() }
            XCTAssertTrue(gate.waitForRelease())
            return PlatformImage()
        }
        let requests = wants.map { want in
            pictures.fetch(want) { _ in
                XCTAssertTrue(Thread.isMainThread)
                XCTAssertNotEqual(want, wants[0])
                XCTAssertNotNil(pictures.kept(want))
                complete.fulfill()
            }
        }
        wait(for: [busy], timeout: 5)
        requests[0].stop()
        gate.release()
        wait(for: [complete], timeout: 5)
        let hit = expectation(description: "nearby size hits the same rung")
        let nearby = Want(url: wants[1].url, wide: 110, high: 80)
        XCTAssertNotNil(pictures.kept(nearby))
        let stopped = pictures.fetch(nearby) { _ in XCTFail("Cancelled cache hit was delivered") }
        stopped.stop()
        _ = pictures.fetch(nearby) { _ in hit.fulfill() }
        wait(for: [hit], timeout: 2)
    }

    func testAVisibleTileSharesItsWarmDecodeAfterTheFirstReaderStops() throws {
        let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try Data([0]).write(to: file)
        defer { try? FileManager.default.removeItem(at: file) }

        let gate = Gate()
        let started = expectation(description: "warm decode entered")
        let visible = expectation(description: "visible tile got its picture")
        let pictures = UrlPictures { _, _ in
            let (_, call) = gate.enter()
            defer { gate.leave() }
            XCTAssertEqual(call, 1, "Both readers use the same decode")
            if call == 1 { started.fulfill() }
            XCTAssertTrue(gate.waitForRelease())
            return PlatformImage()
        }
        let first = Want(url: file.absoluteString, wide: 100, high: 80)
        let second = Want(url: file.absoluteString, wide: 110, high: 80, pixels: true)
        let stopped = pictures.fetch(first) { _ in XCTFail("Stopped reader got a picture") }
        wait(for: [started], timeout: 5)
        _ = pictures.fetch(second) { answer in
            guard case .painted = answer else { return XCTFail("Visible tile lost its picture") }
            XCTAssertTrue(Thread.isMainThread)
            XCTAssertNotNil(pictures.kept(first))
            visible.fulfill()
        }
        stopped.stop()
        gate.release()
        wait(for: [visible], timeout: 5)
    }

    func testTheDecodedByteBudgetEvictsPicturesBeforeTheCountLimit() throws {
        let context = try XCTUnwrap(CGContext(
            data: nil, width: 32, height: 32, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue
        ))
        let bitmap = try XCTUnwrap(context.makeImage())
        #if canImport(UIKit)
        let image = PlatformImage(cgImage: bitmap)
        #else
        let image = PlatformImage(cgImage: bitmap, size: CGSize(width: bitmap.width, height: bitmap.height))
        #endif
        let bytes = bitmap.bytesPerRow * bitmap.height
        let pictures = UrlPictures(most: 50, decodedBytes: bytes * 2)
        let wants = (0..<3).map { Want(url: "file:///picture-\($0)", wide: 80, high: 80) }
        for want in wants { pictures.remember(want, image) }

        XCTAssertNil(pictures.kept(wants[0]))
        XCTAssertNotNil(pictures.kept(wants[1]))
        XCTAssertNotNil(pictures.kept(wants[2]))
    }
}
