import AVFoundation
import Foundation
import UniformTypeIdentifiers

/// `AVAssetResourceLoaderDelegate` for `*.googlevideo.com` streams on iOS.
///
/// Mirrors Android's `GooglevideoDataSource.kt`:
/// - Sends client-matching `User-Agent` (and `Origin`/`Referer` for `WEB_REMIX` / `WEB`) instead
///   of AVFoundation's default agent, which `googlevideo.com` rejects with HTTP 403.
/// - Caps each upstream HTTP `Range` request at 1 MiB (`chunkBytes`) so YouTube does not throttle
///   open-ended range fetches.
/// - Refuses cross-protocol (HTTPS → HTTP) redirects.
/// Shared `URLSessionTaskDelegate` for all `IosGooglevideoLoader` instances so HTTP/2 and TLS
/// connections are pooled process-wide without retaining individual loaders via `delegate: self`.
private final class GooglevideoSharedSessionDelegate: NSObject, URLSessionTaskDelegate,
    @unchecked Sendable
{
    private let lock = NSLock()
    private var taskOrigins: [Int: URL] = [:]

    func register(task: URLSessionTask, originalURL: URL) {
        lock.lock()
        taskOrigins[task.taskIdentifier] = originalURL
        lock.unlock()
    }

    func unregister(task: URLSessionTask) {
        lock.lock()
        taskOrigins.removeValue(forKey: task.taskIdentifier)
        lock.unlock()
    }

    func urlSession(
        _ session: URLSession,
        task: URLSessionTask,
        willPerformHTTPRedirection response: HTTPURLResponse,
        newRequest request: URLRequest,
        completionHandler: @escaping (URLRequest?) -> Void
    ) {
        // Never allow HTTPS → HTTP downgrade on redirects.
        if request.url?.scheme?.lowercased() != "https" {
            completionHandler(nil)
            return
        }
        lock.lock()
        let origin = taskOrigins[task.taskIdentifier]
        lock.unlock()
        var redirected = request
        if let originURL = origin ?? request.url {
            for (k, v) in IosGooglevideoLoader.headersForGooglevideoUrl(originURL.absoluteString) {
                redirected.setValue(v, forHTTPHeaderField: k)
            }
        }
        completionHandler(redirected)
    }

    func urlSession(
        _ session: URLSession,
        task: URLSessionTask,
        didCompleteWithError error: Error?
    ) {
        unregister(task: task)
    }
}

final class IosGooglevideoLoader: NSObject, AVAssetResourceLoaderDelegate, @unchecked Sendable {
    static let customScheme = "azurose-gv"
    static let chunkBytes: Int64 = 1 << 20 // 1 MiB
    static let maxCachedStreamBytes: Int64 = IosStreamTempBuffer.maxCachedStreamBytes

    /// Must match `STREAM_PROBE_USER_AGENT` in `crates/azurose-online`.
    static let defaultUserAgent =
        "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    /// Must match `WEB_USER_AGENT` in `crates/azurose-online/src/ytm/stream.rs`.
    static let webUserAgent =
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0"
    /// Must match `VISIONOS_UA` in `crates/azurose-online/src/ytm/stream.rs`.
    static let visionOsUserAgent =
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15"
    static let musicOrigin = "https://music.youtube.com"
    static let musicReferer = "https://music.youtube.com/"

    private static let sharedDelegate = GooglevideoSharedSessionDelegate()
    private static let sharedSession: URLSession = {
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForRequest = 15
        config.timeoutIntervalForResource = 60
        config.requestCachePolicy = .reloadIgnoringLocalCacheData
        return URLSession(configuration: config, delegate: sharedDelegate, delegateQueue: nil)
    }()

    private let originalURL: URL
    private let isVideo: Bool
    private let queue = DispatchQueue(label: "dev.okarin.azurose.googlevideo-loader", qos: .userInitiated)

    private struct PendingRequest {
        let loadingRequest: AVAssetResourceLoadingRequest
        let offset: Int64
        let requestedEnd: Int64?
    }

    private let lock = NSLock()
    private var activeTasks: [ObjectIdentifier: URLSessionDataTask] = [:]
    private var bgTask: URLSessionDataTask?
    private var bgRange: (start: Int64, endInclusive: Int64)?
    private var waitingRequests: [PendingRequest] = []
    private var cachedContentLength: Int64?
    private var cachedContentType: String?
    private let tempBuffer: IosStreamTempBuffer?
    private var fullyLoadedNotified = false
    private var cancelled = false
    private var onFullyLoadedCallback: (() -> Void)?

    /// Fired at most once (on the loader's serial queue) when an audio stream finishes downloading
    /// into its local temporary buffer (`contiguousBytes == totalLength`).
    var onFullyLoaded: (() -> Void)? {
        get { withLock { onFullyLoadedCallback } }
        set {
            let alreadyComplete: Bool = withLock {
                self.onFullyLoadedCallback = newValue
                return self.fullyLoadedNotified && !self.cancelled
            }
            if alreadyComplete, let cb = newValue {
                queue.async { cb() }
            }
        }
    }

    var isFullyLoaded: Bool {
        withLock { fullyLoadedNotified && !cancelled }
    }

    init(originalURL: URL, isVideo: Bool) {
        self.originalURL = originalURL
        self.isVideo = isVideo
        self.tempBuffer = isVideo ? nil : IosStreamTempBuffer()
        super.init()
    }

    deinit {
        tempBuffer?.closeAndRemove()
    }

    /// Starts sequentially downloading an audio stream into a temporary file ahead of playback
    /// (used for the next queued track once the current track is fully loaded).
    func startPreload() {
        guard !isVideo else { return }
        queue.async { [weak self] in
            self?.scheduleBackgroundFillOnQueue()
        }
    }

    /// Rewrites `https://...` to `azurose-gv://...` so `AVURLAsset` hands every request to this
    /// delegate instead of hitting `googlevideo.com` directly with AVFoundation's default headers.
    func makeAsset() -> AVURLAsset {
        var components = URLComponents(url: originalURL, resolvingAgainstBaseURL: false)
        components?.scheme = Self.customScheme
        let proxyURL = components?.url ?? originalURL
        let asset = AVURLAsset(url: proxyURL)
        asset.resourceLoader.setDelegate(self, queue: queue)
        return asset
    }

    func cancelAll() {
        let (tasks, waiters): ([URLSessionDataTask], [PendingRequest]) = withLock {
            self.cancelled = true
            self.onFullyLoadedCallback = nil
            var list = Array(self.activeTasks.values)
            self.activeTasks.removeAll()
            if let bg = self.bgTask {
                list.append(bg)
                self.bgTask = nil
                self.bgRange = nil
            }
            let pending = self.waitingRequests
            self.waitingRequests.removeAll()
            self.tempBuffer?.closeAndRemove()
            return (list, pending)
        }
        for task in tasks {
            task.cancel()
        }
        let cancelErr = NSError(domain: NSURLErrorDomain, code: NSURLErrorCancelled)
        for waiter in waiters where !waiter.loadingRequest.isCancelled {
            waiter.loadingRequest.finishLoading(with: cancelErr)
        }
    }

    // MARK: - AVAssetResourceLoaderDelegate

    func resourceLoader(
        _ resourceLoader: AVAssetResourceLoader,
        shouldWaitForLoadingOfRequestedResource loadingRequest: AVAssetResourceLoadingRequest
    ) -> Bool {
        guard !withLock({ self.cancelled }) else {
            loadingRequest.finishLoading(with: NSError(domain: NSURLErrorDomain, code: NSURLErrorCancelled))
            return true
        }
        if let infoRequest = loadingRequest.contentInformationRequest,
           let cachedLen = withLock({ self.cachedContentLength })
        {
            fillContentInfo(infoRequest, length: cachedLen, contentType: withLock { self.cachedContentType })
            if loadingRequest.dataRequest == nil {
                loadingRequest.finishLoading()
                return true
            }
        }
        startRequest(for: loadingRequest)
        return true
    }

    func resourceLoader(
        _ resourceLoader: AVAssetResourceLoader,
        didCancel loadingRequest: AVAssetResourceLoadingRequest
    ) {
        let key = ObjectIdentifier(loadingRequest)
        let task: URLSessionDataTask? = withLock {
            self.waitingRequests.removeAll { ObjectIdentifier($0.loadingRequest) == key }
            return self.activeTasks.removeValue(forKey: key)
        }
        task?.cancel()
    }

    // MARK: - Chunked range fetching

    private func startRequest(for loadingRequest: AVAssetResourceLoadingRequest) {
        let startOffset: Int64
        let requestedEnd: Int64?
        if let dataRequest = loadingRequest.dataRequest {
            startOffset = max(0, dataRequest.currentOffset)
            if dataRequest.requestsAllDataToEndOfResource {
                requestedEnd = nil
            } else {
                let len = Int64(max(0, dataRequest.requestedLength))
                let endOffset = dataRequest.requestedOffset + len
                requestedEnd = max(startOffset, endOffset)
            }
        } else {
            startOffset = 0
            requestedEnd = 2 // Small probe for contentInformationRequest only
        }
        fetchChunk(loadingRequest: loadingRequest, offset: startOffset, requestedEnd: requestedEnd)
    }

    private func fetchChunk(
        loadingRequest: AVAssetResourceLoadingRequest,
        offset: Int64,
        requestedEnd: Int64?
    ) {
        guard !loadingRequest.isCancelled && !withLock({ self.cancelled }) else {
            return
        }
        if let total = withLock({ self.cachedContentLength }), offset >= total {
            loadingRequest.finishLoading()
            return
        }
        if let requestedEnd, offset >= requestedEnd {
            loadingRequest.finishLoading()
            return
        }

        // Fast path: serve already-buffered prefix bytes straight from the temp file.
        if let dataRequest = loadingRequest.dataRequest,
           let cachedSlice = readCachedPrefix(offset: offset, requestedEnd: requestedEnd)
        {
            let infoMeta: (Int64?, String?) = withLock {
                (self.cachedContentLength, self.cachedContentType)
            }
            if let infoRequest = loadingRequest.contentInformationRequest,
               let knownLen = infoMeta.0
            {
                fillContentInfo(infoRequest, length: knownLen, contentType: infoMeta.1)
            }
            dataRequest.respond(with: cachedSlice)
            let nextOffset = offset + Int64(cachedSlice.count)
            if let knownTotal = infoMeta.0, nextOffset >= knownTotal {
                loadingRequest.finishLoading()
                return
            }
            if let requestedEnd, nextOffset >= requestedEnd {
                loadingRequest.finishLoading()
                return
            }
            fetchChunk(loadingRequest: loadingRequest, offset: nextOffset, requestedEnd: requestedEnd)
            return
        }

        // Single-flight coalescing: if the background fill is already fetching the range that
        // covers `offset`, wait for it to land in `tempBuffer` instead of issuing a duplicate
        // parallel HTTP request for the same 1 MiB chunk.
        if !isVideo, loadingRequest.dataRequest != nil {
            let coalesced: Bool = withLock {
                guard let buffer = tempBuffer, !buffer.isClosed,
                      bgTask != nil, let range = bgRange,
                      offset >= range.start, offset <= range.endInclusive
                else {
                    return false
                }
                waitingRequests.append(
                    PendingRequest(
                        loadingRequest: loadingRequest,
                        offset: offset,
                        requestedEnd: requestedEnd
                    )
                )
                return true
            }
            if coalesced {
                return
            }
        }

        let maxChunkEnd = offset + Self.chunkBytes - 1
        var endInclusive = maxChunkEnd
        if let requestedEnd {
            endInclusive = min(endInclusive, requestedEnd - 1)
        }
        if let total = withLock({ self.cachedContentLength }), total > 0 {
            endInclusive = min(endInclusive, total - 1)
        }
        guard endInclusive >= offset else {
            loadingRequest.finishLoading()
            return
        }

        var request = URLRequest(url: originalURL)
        request.httpMethod = "GET"
        request.setValue("bytes=\(offset)-\(endInclusive)", forHTTPHeaderField: "Range")
        request.setValue("identity", forHTTPHeaderField: "Accept-Encoding")
        for (key, value) in Self.headersForGooglevideoUrl(originalURL.absoluteString) {
            request.setValue(value, forHTTPHeaderField: key)
        }

        let key = ObjectIdentifier(loadingRequest)
        let task = Self.sharedSession.dataTask(with: request) { [weak self] data, response, error in
            guard let self = self else { return }
            self.queue.async {
                _ = self.withLock { self.activeTasks.removeValue(forKey: key) }
                guard !loadingRequest.isCancelled && !self.withLock({ self.cancelled }) else {
                    return
                }
                if let error = error {
                    loadingRequest.finishLoading(with: error)
                    return
                }
                guard let http = response as? HTTPURLResponse else {
                    loadingRequest.finishLoading(
                        with: NSError(domain: NSURLErrorDomain, code: NSURLErrorBadServerResponse)
                    )
                    return
                }
                if http.statusCode == 416 {
                    loadingRequest.finishLoading()
                    return
                }
                guard http.statusCode == 200 || http.statusCode == 206 else {
                    loadingRequest.finishLoading(
                        with: NSError(
                            domain: "AzuroseGooglevideo",
                            code: http.statusCode,
                            userInfo: [NSLocalizedDescriptionKey: "HTTP \(http.statusCode)"]
                        )
                    )
                    return
                }

                let totalLength = Self.parseTotalLength(http: http, fallbackDataCount: data?.count ?? 0, offset: offset)
                let contentType = self.resolvedContentType(from: http)
                self.withLock {
                    if let totalLength, totalLength > 0 {
                        self.cachedContentLength = totalLength
                    }
                    self.cachedContentType = contentType
                }
                if let infoRequest = loadingRequest.contentInformationRequest,
                   let total = totalLength ?? self.withLock({ self.cachedContentLength })
                {
                    self.fillContentInfo(infoRequest, length: total, contentType: contentType)
                }

                guard let dataRequest = loadingRequest.dataRequest else {
                    loadingRequest.finishLoading()
                    return
                }

                let bytes = data ?? Data()
                if bytes.isEmpty {
                    loadingRequest.finishLoading()
                    return
                }

                // If the server returned 200 OK full body despite Range, slice to the requested offset.
                let delivered: Data
                if http.statusCode == 200 && offset > 0 {
                    let start = Int(min(offset, Int64(bytes.count)))
                    delivered = bytes.subdata(in: start..<bytes.count)
                } else {
                    delivered = bytes
                }
                if delivered.isEmpty {
                    loadingRequest.finishLoading()
                    return
                }

                dataRequest.respond(with: delivered)
                let nextOffset = offset + Int64(delivered.count)
                let knownTotal = self.withLock { self.cachedContentLength }
                if !self.isVideo, let knownTotal, knownTotal > 0 {
                    self.appendContiguousCacheOnQueue(offset: offset, data: delivered, totalLength: knownTotal)
                    self.scheduleBackgroundFillOnQueue()
                }
                if let knownTotal, nextOffset >= knownTotal {
                    loadingRequest.finishLoading()
                    return
                }
                if let requestedEnd, nextOffset >= requestedEnd {
                    loadingRequest.finishLoading()
                    return
                }
                // Continue fetching the next 1 MiB chunk until the AVFoundation request is fulfilled.
                self.fetchChunk(loadingRequest: loadingRequest, offset: nextOffset, requestedEnd: requestedEnd)
            }
        }
        Self.sharedDelegate.register(task: task, originalURL: originalURL)
        let shouldResume: Bool = withLock {
            if self.cancelled || loadingRequest.isCancelled {
                return false
            }
            self.activeTasks[key] = task
            return true
        }
        if shouldResume {
            task.resume()
        } else {
            Self.sharedDelegate.unregister(task: task)
            task.cancel()
        }
    }

    // MARK: - Full-track temporary buffer & background prefill (audio only)

    private func readCachedPrefix(offset: Int64, requestedEnd: Int64?) -> Data? {
        guard let buffer = tempBuffer else { return nil }
        return withLock {
            guard !cancelled else { return nil }
            return buffer.readPrefix(
                offset: offset,
                requestedEnd: requestedEnd,
                maxChunkBytes: Self.chunkBytes
            )
        }
    }

    private func appendContiguousCacheOnQueue(offset: Int64, data: Data, totalLength: Int64) {
        guard let buffer = tempBuffer, totalLength > 0, totalLength <= Self.maxCachedStreamBytes else {
            return
        }
        let shouldNotify: (() -> Void)? = withLock {
            guard !cancelled else { return nil }
            let complete = buffer.append(offset: offset, data: data, totalLength: totalLength)
            if complete && !fullyLoadedNotified {
                fullyLoadedNotified = true
                return onFullyLoadedCallback
            }
            return nil
        }
        shouldNotify?()
    }

    private func scheduleBackgroundFillOnQueue() {
        guard let buffer = tempBuffer else { return }
        let plan: (start: Int64, endInclusive: Int64)? = withLock {
            guard !cancelled, !buffer.isClosed, bgTask == nil, !fullyLoadedNotified else { return nil }
            if let total = cachedContentLength {
                guard total > 0, total <= Self.maxCachedStreamBytes else { return nil }
                let frontier = buffer.contiguousBytes
                guard frontier < total else {
                    fullyLoadedNotified = true
                    return nil
                }
                let end = min(frontier + Self.chunkBytes - 1, total - 1)
                return (frontier, end)
            }
            // Preload cold start: fetch the first 1 MiB chunk to learn Content-Range and warm moov.
            return (0, Self.chunkBytes - 1)
        }
        if plan == nil {
            let cb = withLock { fullyLoadedNotified && !cancelled ? onFullyLoadedCallback : nil }
            cb?()
            return
        }
        guard let plan else { return }

        var request = URLRequest(url: originalURL)
        request.httpMethod = "GET"
        request.setValue("bytes=\(plan.start)-\(plan.endInclusive)", forHTTPHeaderField: "Range")
        request.setValue("identity", forHTTPHeaderField: "Accept-Encoding")
        for (key, value) in Self.headersForGooglevideoUrl(originalURL.absoluteString) {
            request.setValue(value, forHTTPHeaderField: key)
        }

        let task = Self.sharedSession.dataTask(with: request) { [weak self] data, response, error in
            guard let self = self else { return }
            self.queue.async {
                let (waiters, wasCancelled) = self.withLock { () -> ([PendingRequest], Bool) in
                    self.bgTask = nil
                    self.bgRange = nil
                    let list = self.waitingRequests
                    self.waitingRequests.removeAll()
                    return (list, self.cancelled)
                }
                guard !wasCancelled else {
                    let cancelErr = NSError(domain: NSURLErrorDomain, code: NSURLErrorCancelled)
                    for waiter in waiters where !waiter.loadingRequest.isCancelled {
                        waiter.loadingRequest.finishLoading(with: cancelErr)
                    }
                    return
                }
                guard error == nil,
                      let http = response as? HTTPURLResponse,
                      http.statusCode == 200 || http.statusCode == 206,
                      let bytes = data, !bytes.isEmpty
                else {
                    // Best-effort background fill: wake any coalesced AVPlayer requests so they
                    // fall back to direct fetching instead of stalling.
                    for waiter in waiters {
                        self.fetchChunk(
                            loadingRequest: waiter.loadingRequest,
                            offset: waiter.offset,
                            requestedEnd: waiter.requestedEnd
                        )
                    }
                    return
                }
                let totalLength = Self.parseTotalLength(http: http, fallbackDataCount: bytes.count, offset: plan.start)
                let contentType = self.resolvedContentType(from: http)
                self.withLock {
                    if let totalLength, totalLength > 0 {
                        self.cachedContentLength = totalLength
                    }
                    self.cachedContentType = contentType
                }
                guard let total = totalLength ?? self.withLock({ self.cachedContentLength }),
                      total > 0, total <= Self.maxCachedStreamBytes
                else {
                    for waiter in waiters {
                        self.fetchChunk(
                            loadingRequest: waiter.loadingRequest,
                            offset: waiter.offset,
                            requestedEnd: waiter.requestedEnd
                        )
                    }
                    return
                }
                let delivered: Data
                if http.statusCode == 200 && plan.start > 0 {
                    let start = Int(min(plan.start, Int64(bytes.count)))
                    delivered = bytes.subdata(in: start..<bytes.count)
                } else {
                    delivered = bytes
                }
                self.appendContiguousCacheOnQueue(offset: plan.start, data: delivered, totalLength: total)
                // Start the next sequential chunk before draining waiters so any waiter that
                // finishes the newly cached chunk immediately coalesces onto the next bgTask.
                if !self.isFullyLoaded {
                    self.scheduleBackgroundFillOnQueue()
                }
                for waiter in waiters where !waiter.loadingRequest.isCancelled {
                    if let infoRequest = waiter.loadingRequest.contentInformationRequest {
                        self.fillContentInfo(infoRequest, length: total, contentType: contentType)
                    }
                    self.fetchChunk(
                        loadingRequest: waiter.loadingRequest,
                        offset: waiter.offset,
                        requestedEnd: waiter.requestedEnd
                    )
                }
            }
        }
        Self.sharedDelegate.register(task: task, originalURL: originalURL)
        let shouldResume: Bool = withLock {
            if self.cancelled {
                return false
            }
            self.bgTask = task
            self.bgRange = (plan.start, plan.endInclusive)
            return true
        }
        if shouldResume {
            task.resume()
        } else {
            Self.sharedDelegate.unregister(task: task)
            task.cancel()
        }
    }

    private func fillContentInfo(
        _ info: AVAssetResourceLoadingContentInformationRequest,
        length: Int64,
        contentType: String?
    ) {
        info.isByteRangeAccessSupported = true
        info.contentLength = length
        info.contentType = contentType ?? (isVideo ? UTType.mpeg4Movie.identifier : UTType.mpeg4Audio.identifier)
    }

    private func resolvedContentType(from http: HTTPURLResponse) -> String {
        if let rawMime = http.mimeType?.lowercased() {
            if rawMime.contains("audio/mp4") || rawMime.contains("audio/m4a") {
                return UTType.mpeg4Audio.identifier
            }
            if rawMime.contains("video/mp4") {
                return UTType.mpeg4Movie.identifier
            }
            if let ut = UTType(mimeType: rawMime) {
                return ut.identifier
            }
        }
        return isVideo ? UTType.mpeg4Movie.identifier : UTType.mpeg4Audio.identifier
    }

    // MARK: - Pure helpers (unit-tested)

    static func headersForGooglevideoUrl(_ url: String) -> [String: String] {
        switch queryParameter(url, name: "c")?.uppercased() {
        case "WEB_REMIX", "WEB":
            return [
                "User-Agent": webUserAgent,
                "Origin": musicOrigin,
                "Referer": musicReferer,
            ]
        case "VISIONOS":
            return [
                "User-Agent": visionOsUserAgent,
            ]
        default:
            return [
                "User-Agent": defaultUserAgent,
            ]
        }
    }

    static func queryParameter(_ url: String, name: String) -> String? {
        guard let qIndex = url.firstIndex(of: "?") else { return nil }
        let afterQ = url[url.index(after: qIndex)...]
        let query = afterQ.split(separator: "#", maxSplits: 1).first ?? afterQ
        for part in query.split(separator: "&") {
            let pieces = part.split(separator: "=", maxSplits: 1)
            if pieces.count == 2 && pieces[0] == name {
                return String(pieces[1])
            }
        }
        return nil
    }

    static func parseContentRangeTotal(_ rawHeader: String?) -> Int64? {
        guard let raw = rawHeader?.trimmingCharacters(in: .whitespacesAndNewlines),
              raw.lowercased().hasPrefix("bytes ")
        else { return nil }
        let spec = raw.dropFirst(6).trimmingCharacters(in: .whitespaces)
        guard let slash = spec.firstIndex(of: "/") else { return nil }
        let rangePart = spec[..<slash]
        let totalPart = spec[spec.index(after: slash)...]
        guard let dash = rangePart.firstIndex(of: "-"),
              let start = Int64(rangePart[..<dash]),
              let endInclusive = Int64(rangePart[rangePart.index(after: dash)...]),
              let total = Int64(totalPart),
              start >= 0, endInclusive >= start, total > endInclusive
        else { return nil }
        return total
    }

    private static func parseTotalLength(http: HTTPURLResponse, fallbackDataCount: Int, offset: Int64) -> Int64? {
        for (k, v) in http.allHeaderFields {
            if let key = k as? String, key.caseInsensitiveCompare("Content-Range") == .orderedSame,
               let str = v as? String, let total = parseContentRangeTotal(str)
            {
                return total
            }
        }
        if http.statusCode == 200 {
            if http.expectedContentLength > 0 {
                return http.expectedContentLength
            }
            if offset == 0 && fallbackDataCount > 0 {
                return Int64(fallbackDataCount)
            }
        }
        return nil
    }

    private func withLock<T>(_ body: () -> T) -> T {
        lock.lock()
        defer { lock.unlock() }
        return body()
    }
}
