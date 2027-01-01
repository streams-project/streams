#if os(iOS)
import AVKit
import Contract
import Foundation
import Network
import Ports
import UIKit

/// The downloads port over the system's own background transfers, which go on while the app is away
/// or has been closed by the system. It says how each file is doing and decides nothing: what may be
/// kept, and until when, comes with each order.
///
/// There are two lines, one that may use any connection and one that may not use a metered one,
/// because the system takes that rule from the line and not from the file. Each moves one at a time.
public final class BackgroundDownloads: NSObject, Downloads, URLSessionDownloadDelegate, @unchecked Sendable {
    /// What a download may use now.
    enum Reach { case none, metered, free }

    private static let sayEvery: TimeInterval = 1
    private static let triesMax = 2
    private static let name = "downloads"

    /// The system's call for the app it woke, answered once everything that ended was dealt with.
    @MainActor private static var woken: [String: () -> Void] = [:]

    private let files: KeptFiles
    private let cancel: (URLSessionDownloadTask, @escaping @Sendable (Data?) -> Void) -> Void
    /// Everything below is touched here alone.
    private let work = DispatchQueue(label: "downloads")
    private var any: URLSession!
    private var free: URLSession!
    private var watch: NWPathMonitor?
    private var reach = Reach.free
    private var orders: [String: KeptFiles.Order] = [:]
    /// The system's film page that `play` laid over the app.
    @MainActor private weak var over: AVPlayerViewController?
    private var tasks: [String: URLSessionDownloadTask] = [:]
    private struct Stopping {
        let task: URLSessionDownloadTask
        var next: KeptFiles.Order?
        var keep = true
    }
    private var stopping: [String: Stopping] = [:]
    private var tries: [String: Int] = [:]
    private var saidAt: [String: Date] = [:]
    private var waiting: [String: TransferState] = [:]
    /// Orders wait until what the system was already moving is known.
    private var adopted = false
    private var held: [() -> Void] = []
    private var say: @Sendable (String, TransferState, Int64?) -> Void = { _, _, _ in }

    public override convenience init() {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first!
        self.init(files: KeptFiles(folder: base.appendingPathComponent(Self.name, isDirectory: true))) { line in
            let made = URLSessionConfiguration.background(withIdentifier: "\(Bundle.main.bundleIdentifier ?? "app").\(Self.name).\(line)")
            made.sessionSendsLaunchEvents = true
            made.isDiscretionary = false
            return made
        }
        let monitor = NWPathMonitor()
        monitor.pathUpdateHandler = { [weak self] path in
            self?.onReach(path.status != .satisfied ? .none : path.isExpensive || path.isConstrained ? .metered : .free)
        }
        monitor.start(queue: work)
        watch = monitor
    }

    init(
        files: KeptFiles,
        cancel: @escaping (URLSessionDownloadTask, @escaping @Sendable (Data?) -> Void) -> Void = { $0.cancel(byProducingResumeData: $1) },
        line: (String) -> URLSessionConfiguration
    ) {
        self.files = files
        self.cancel = cancel
        super.init()
        let queue = OperationQueue()
        queue.underlyingQueue = work
        queue.maxConcurrentOperationCount = 1
        func session(_ name: String, metered: Bool) -> URLSession {
            let made = line(name)
            made.httpMaximumConnectionsPerHost = 1
            made.allowsExpensiveNetworkAccess = metered
            made.allowsConstrainedNetworkAccess = metered
            made.urlCache = nil
            made.httpCookieStorage = nil
            return URLSession(configuration: made, delegate: self, delegateQueue: queue)
        }
        any = session("any", metered: true)
        free = session("free", metered: false)
        let both = [any!, free!]
        let group = DispatchGroup()
        for session in both {
            group.enter()
            session.getAllTasks { [weak self] found in
                guard let self else { return group.leave() }
                self.work.async {
                    for case let task as URLSessionDownloadTask in found { self.adopt(task) }
                    group.leave()
                }
            }
        }
        group.notify(queue: work) { [weak self] in
            guard let self else { return }
            self.adopted = true
            let held = self.held
            self.held = []
            held.forEach { $0() }
        }
    }

    deinit {
        watch?.cancel()
    }

    /// Whether the system may be told this app is done with what it was woken for.
    @MainActor public static func woke(_ line: String, _ done: @escaping () -> Void) {
        woken[line] = done
    }

    public func listen(_ say: @escaping @Sendable (String, TransferState, Int64?) -> Void) {
        later { [self] in
            self.say = say
            for whole in files.wholes() { say(whole.key, .done, whole.bytes) }
            for (key, state) in waiting { say(key, state, nil) }
        }
    }

    public func start(_ key: String, _ file: TransferFile) {
        let order = KeptFiles.Order(key, file)
        later { [self] in start(order) }
    }

    public func pause(_ key: String) {
        later { [self] in stop(key) }
    }

    public func remove(_ key: String) {
        later { [self] in
            tasks[key]?.cancel()
            drop(key)
            stopping[key]?.next = nil
            stopping[key]?.keep = false
            files.remove(key)
        }
    }

    public func ready(_ key: String) async -> URL? {
        await withCheckedContinuation { back in work.async { back.resume(returning: self.files.ready(key)) } }
    }

    public func storage() async -> Storage {
        await withCheckedContinuation { back in
            work.async {
                let moving = self.tasks.values.reduce(Int64(0)) { $0 + $1.countOfBytesReceived }
                back.resume(returning: self.files.storage(moving: moving))
            }
        }
    }

    /// The system's own film page over the app. It brings its own way out, turning and subtitles.
    @MainActor public func play(_ key: String) async -> Bool {
        guard let address = await ready(key) else { return false }
        let film = AVURLAsset(url: address)
        guard (try? await film.load(.isPlayable)) == true else { return false }
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        guard var top = scenes.flatMap(\.windows).first(where: \.isKeyWindow)?.rootViewController else { return false }
        while let over = top.presentedViewController { top = over }
        let page = AVPlayerViewController()
        page.player = AVPlayer(playerItem: AVPlayerItem(asset: film))
        try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .moviePlayback)
        try? AVAudioSession.sharedInstance().setActive(true)
        top.present(page, animated: true) { page.player?.play() }
        over = page
        return true
    }

    @MainActor public func stopPlaying() {
        over?.player?.pause()
        over?.dismiss(animated: false)
        over = nil
    }

    // The line.

    private func later(_ act: @escaping () -> Void) {
        work.async { if self.adopted { act() } else { self.held.append(act) } }
    }

    private func adopt(_ task: URLSessionDownloadTask) {
        guard let key = task.taskDescription, let order = files.order(key), task.state == .running || task.state == .suspended else {
            return task.cancel()
        }
        orders[key] = order
        tasks[key] = task
    }

    private func start(_ order: KeptFiles.Order) {
        let key = order.key
        if stopping[key] != nil {
            stopping[key]?.next = order
            return
        }
        if files.renew(order) {
            drop(key)
            return say(key, .done, order.bytes)
        }
        // The system may have been moving this very file since before the app was opened.
        if let task = tasks[key], let now = orders[key], now.sameFile(order), now.url == order.url, now.wifiOnly == order.wifiOnly {
            orders[key] = order
            files.began(order)
            return standing(key, task)
        }
        if tasks[key] != nil {
            stop(key, next: order)
            return
        }
        let others = orders.values.filter { $0.key != key }
        if let no = files.refusal(order, others: Array(others)) {
            drop(key)
            return say(key, no, nil)
        }
        tries[key] = 0
        begin(order)
    }

    private func begin(_ order: KeptFiles.Order) {
        guard let url = URL(string: order.url) else { return say(order.key, .failed, nil) }
        let line: URLSession = order.wifiOnly ? free : any
        let task: URLSessionDownloadTask
        if let before = files.resume(order) {
            task = line.downloadTask(withResumeData: before)
        } else {
            var ask = URLRequest(url: url)
            ask.setValue("identity", forHTTPHeaderField: "Accept-Encoding")
            task = line.downloadTask(with: ask)
        }
        task.taskDescription = order.key
        task.countOfBytesClientExpectsToReceive = order.bytes
        files.began(order)
        orders[order.key] = order
        tasks[order.key] = task
        task.resume()
        standing(order.key, task)
    }

    private func drop(_ key: String) {
        orders[key] = nil
        tasks[key] = nil
        tries[key] = nil
        saidAt[key] = nil
        waiting[key] = nil
    }

    /// A replacement must wait until the old task has returned its resume data.
    private func stop(_ key: String, next: KeptFiles.Order? = nil) {
        if stopping[key] != nil {
            stopping[key]?.next = next
            return
        }
        guard let task = tasks[key] else { return }
        drop(key)
        stopping[key] = Stopping(task: task, next: next)
        cancel(task) { [weak self] data in
            guard let self else { return }
            self.work.async {
                guard self.stopping[key]?.task === task,
                      let stopped = self.stopping.removeValue(forKey: key) else { return }
                if stopped.keep { self.files.rest(key, data) }
                if let next = stopped.next { self.start(next) }
            }
        }
    }

    func reached(_ now: Reach) {
        work.async { self.onReach(now) }
    }

    private func onReach(_ now: Reach) {
        reach = now
        for (key, task) in tasks { standing(key, task) }
    }

    /// Says what a file waits for, and that it moves again once it waits no more.
    private func standing(_ key: String, _ task: URLSessionDownloadTask) {
        guard let order = orders[key] else { return }
        let state: TransferState? = switch reach {
        case .none: .waitingConnection
        case .metered: order.wifiOnly ? .waitingWifi : nil
        case .free: nil
        }
        if waiting[key] == state { return }
        waiting[key] = state
        if let state { say(key, state, nil) }
    }

    private func moved(_ task: URLSessionTask, _ bytes: Int64, at once: Bool = false) {
        guard let key = task.taskDescription, tasks[key] === task else { return }
        waiting[key] = nil
        let now = Date()
        if !once, let last = saidAt[key], now.timeIntervalSince(last) < Self.sayEvery { return }
        saidAt[key] = now
        say(key, .running, bytes)
    }

    /// It ended without the file. One that may do better is tried again a few times.
    private func ended(_ key: String, _ state: TransferState, again: Bool = false) {
        guard let order = orders[key] else { return }
        tasks[key] = nil
        let tried = (tries[key] ?? 0) + 1
        if again, tried <= Self.triesMax {
            tries[key] = tried
            return begin(order)
        }
        drop(key)
        say(key, state, nil)
    }

    // The system's answers, all on `work`.

    public func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didResumeAtOffset offset: Int64, expectedTotalBytes: Int64) {
        moved(downloadTask, offset, at: true)
    }

    public func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didWriteData written: Int64, totalBytesWritten: Int64, totalBytesExpectedToWrite expected: Int64) {
        // A refusal has a body of its own, and its size is not the file's.
        guard let code = (downloadTask.response as? HTTPURLResponse)?.statusCode, code == 200 || code == 206 else { return }
        guard let key = downloadTask.taskDescription, let order = orders[key], tasks[key] === downloadTask else { return }
        if totalBytesWritten > order.bytes || (expected > 0 && expected != order.bytes) {
            downloadTask.cancel()
            return ended(key, .failed)
        }
        moved(downloadTask, totalBytesWritten)
    }

    public func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didFinishDownloadingTo location: URL) {
        guard let key = downloadTask.taskDescription,
              tasks[key] === downloadTask || (!adopted && tasks[key] == nil),
              let order = orders[key] ?? files.order(key) else { return }
        orders[key] = order
        switch (downloadTask.response as? HTTPURLResponse)?.statusCode ?? 0 {
        case 200, 206: break
        case 401, 403, 410: return ended(key, .stale)
        case 408, 416, 429, 500...: return ended(key, .failed, again: true)
        default: return ended(key, .failed)
        }
        // The system takes its file back when this returns.
        let part = files.landing(key)
        try? FileManager.default.removeItem(at: part)
        do {
            try FileManager.default.moveItem(at: location, to: part)
        } catch {
            return ended(key, .noRoom)
        }
        let state = files.take(part, order)
        drop(key)
        say(key, state, state == .done ? order.bytes : nil)
    }

    public func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        guard let error = error as NSError?, let key = task.taskDescription else { return }
        guard tasks[key] === task else {
            // It ended while the app was closed: what came is worth keeping if the file is still wanted.
            if !adopted, tasks[key] == nil, files.order(key) != nil {
                files.rest(key, error.userInfo[NSURLSessionDownloadTaskResumeData] as? Data)
            }
            return
        }
        files.rest(key, error.userInfo[NSURLSessionDownloadTaskResumeData] as? Data)
        switch error.code {
        case NSURLErrorCannotWriteToFile, NSURLErrorCannotCreateFile, NSFileWriteOutOfSpaceError: ended(key, .noRoom)
        case NSURLErrorUserAuthenticationRequired: ended(key, .stale)
        default: ended(key, .failed, again: true)
        }
    }

    public func urlSessionDidFinishEvents(forBackgroundURLSession session: URLSession) {
        guard let line = session.configuration.identifier else { return }
        Task { @MainActor in Self.woken.removeValue(forKey: line)?() }
    }
}
#endif
