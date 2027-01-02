import AVFoundation
import Foundation
import UniformTypeIdentifiers

/// `AVAssetResourceLoaderDelegate` for `*.googlevideo.com` streams on iOS.
///
/// Mirrors Android's `GooglevideoDataSource.kt`:
/// - Sends client-matching `User-Agent` (and `Origin`/`Referer` for `WEB_REMIX` / `WEB`) instead
///   of AVFoundation's default agent, which `googlevideo.com` rejects with HTTP 403.
/// - Caps each upstream HTTP `Range` request at 4 MiB (`chunkBytes`) so YouTube does not throttle
///   open-ended range fetches.
/// - Hands bytes to `AVPlayer` while they download, never waiting for a whole chunk, so a track
///   starts as soon as its first seconds are there.
/// - Refuses cross-protocol (HTTPS → HTTP) redirects.
///
/// Audio is downloaded front to back into a temporary file by one background fill, and player
/// requests are served from that file as it grows. Only a request far ahead of the fill (a seek)
/// opens its own connection. Video has no temporary file: each request is its own connection.
///
/// Everything runs on `queue`, except the few values behind `lock`.
final class IosGooglevideoLoader: NSObject, AVAssetResourceLoaderDelegate, @unchecked Sendable {
    static let customScheme = "azurose-gv"
    static let chunkBytes: Int64 = 4 << 20 // 4 MiB
    /// Largest piece read back from the temporary file for one `respond(with:)`.
    static let readSliceBytes: Int64 = 1 << 20
    /// A request at most this far ahead of the background fill waits for it.
    static let maxFillWaitBytes: Int64 = 256 << 10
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

    private static let sharedDelegate = IosGooglevideoSharedSessionDelegate()
    private static let sharedSession: URLSession = {
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForRequest = 15
        // One task now carries up to 4 MiB, so leave slow connections time to finish it; a
        // stalled one still ends after `timeoutIntervalForRequest`.
        config.timeoutIntervalForResource = 300
        config.requestCachePolicy = .reloadIgnoringLocalCacheData
        return URLSession(configuration: config, delegate: sharedDelegate, delegateQueue: nil)
    }()

    private let originalURL: URL
    private let isVideo: Bool
    private let queue = DispatchQueue(label: "dev.okarin.azurose.googlevideo-loader", qos: .userInitiated)

    /// One `Range` request on the wire.
    private final class RangeFetch {
        let start: Int64
        let endInclusive: Int64
        var task: URLSessionDataTask?
        /// Set once an acceptable response arrived.
        var cursor: IosStreamRangeCursor?
        /// Why the response was refused.
        var refusal: Error?
        var isEndOfStream = false

        init(start: Int64, endInclusive: Int64) {
            self.start = start
            self.endInclusive = endInclusive
        }
    }

    /// An `AVPlayer` request that still wants bytes.
    private final class PendingRequest {
        let loadingRequest: AVAssetResourceLoadingRequest
        var offset: Int64
        let requestedEnd: Int64?
        /// Its own connection, when the background fill does not cover it.
        var fetch: RangeFetch?

        init(loadingRequest: AVAssetResourceLoadingRequest, offset: Int64, requestedEnd: Int64?) {
            self.loadingRequest = loadingRequest
            self.offset = offset
            self.requestedEnd = requestedEnd
        }
    }

    // Confined to `queue`.
    private var resolvedURL: URL
    private var pending: [ObjectIdentifier: PendingRequest] = [:]
    private var fill: RangeFetch?
    private var fillDisabled = false
    private var contentLength: Int64?
    private var contentType: String?
    private let tempBuffer: IosStreamTempBuffer?

    // Behind `lock`.
    private let lock = NSLock()
    private var fullyLoaded = false
    private var cancelled = false
    private var onFullyLoadedCallback: (() -> Void)?

    /// Fired at most once (on the loader's serial queue) when an audio stream finishes downloading
    /// into its local temporary buffer (`contiguousBytes == totalLength`).
    var onFullyLoaded: (() -> Void)? {
        get { withLock { onFullyLoadedCallback } }
        set {
            let alreadyComplete: Bool = withLock {
                self.onFullyLoadedCallback = newValue
                return self.fullyLoaded && !self.cancelled
            }
            if alreadyComplete, let cb = newValue {
                queue.async { cb() }
            }
        }
    }

    var isFullyLoaded: Bool {
        withLock { fullyLoaded && !cancelled }
    }

    private var isCancelled: Bool {
        withLock { cancelled }
    }

    init(originalURL: URL, isVideo: Bool) {
        self.originalURL = originalURL
        self.resolvedURL = originalURL
        self.isVideo = isVideo
        self.tempBuffer = isVideo ? nil : IosStreamTempBuffer()
        super.init()
    }

    deinit {
        tempBuffer?.closeAndRemove()
    }

    /// Starts downloading an audio stream into its temporary file, ahead of the first `AVPlayer`
    /// request. Those requests then join this download instead of opening their own.
    func startPreload() {
        queue.async { [weak self] in
            self?.startFillIfNeeded()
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
        withLock {
            self.cancelled = true
            self.onFullyLoadedCallback = nil
        }
        // Keeps the loader alive until the connections and the temporary file are gone.
        queue.async {
            self.fill?.task?.cancel()
            self.fill = nil
            let error = NSError(domain: NSURLErrorDomain, code: NSURLErrorCancelled)
            for request in Array(self.pending.values) {
                request.fetch?.task?.cancel()
                self.finish(request, error: error)
            }
            self.tempBuffer?.closeAndRemove()
        }
    }

    // MARK: - AVAssetResourceLoaderDelegate (called on `queue`)

    func resourceLoader(
        _ resourceLoader: AVAssetResourceLoader,
        shouldWaitForLoadingOfRequestedResource loadingRequest: AVAssetResourceLoadingRequest
    ) -> Bool {
        addRequest(loadingRequest)
        return true
    }

    func resourceLoader(
        _ resourceLoader: AVAssetResourceLoader,
        didCancel loadingRequest: AVAssetResourceLoadingRequest
    ) {
        dropRequest(loadingRequest)
    }

    func addRequest(_ loadingRequest: AVAssetResourceLoadingRequest) {
        guard !isCancelled else {
            loadingRequest.finishLoading(
                with: NSError(domain: NSURLErrorDomain, code: NSURLErrorCancelled)
            )
            return
        }
        var offset: Int64 = 0
        var requestedEnd: Int64? = 2 // Small probe for contentInformationRequest only
        if let dataRequest = loadingRequest.dataRequest {
            offset = max(0, dataRequest.currentOffset)
            requestedEnd = dataRequest.requestsAllDataToEndOfResource
                ? nil
                : max(offset, dataRequest.requestedOffset + Int64(max(0, dataRequest.requestedLength)))
        }
        let request = PendingRequest(
            loadingRequest: loadingRequest,
            offset: offset,
            requestedEnd: requestedEnd
        )
        pending[ObjectIdentifier(loadingRequest)] = request
        serve(request)
    }

    func dropRequest(_ loadingRequest: AVAssetResourceLoadingRequest) {
        pending.removeValue(forKey: ObjectIdentifier(loadingRequest))?.fetch?.task?.cancel()
    }

    // MARK: - Serving player requests

    /// Gives `request` everything available now, then leaves it waiting on the background fill or
    /// opens a connection for it.
    private func serve(_ request: PendingRequest) {
        guard request.fetch == nil,
              pending[ObjectIdentifier(request.loadingRequest)] === request
        else { return }
        guard !request.loadingRequest.isCancelled else {
            pending.removeValue(forKey: ObjectIdentifier(request.loadingRequest))
            return
        }
        fillContentInfoIfKnown(request)
        while request.loadingRequest.dataRequest != nil,
              let slice = tempBuffer?.readPrefix(
                  offset: request.offset,
                  requestedEnd: request.requestedEnd,
                  maxChunkBytes: Self.readSliceBytes
              ),
              !slice.isEmpty
        {
            deliver(slice, to: request)
        }
        if isSatisfied(request) {
            finish(request)
            return
        }
        if let fill = fill, let buffer = tempBuffer,
           request.offset >= fill.start, request.offset <= fill.endInclusive,
           request.offset - buffer.contiguousBytes <= Self.maxFillWaitBytes
        {
            return
        }
        startDirectFetch(for: request)
    }

    private func servePending() {
        for request in Array(pending.values) {
            serve(request)
        }
    }

    private func isSatisfied(_ request: PendingRequest) -> Bool {
        if request.loadingRequest.dataRequest == nil {
            return contentLength != nil
        }
        if let total = contentLength, request.offset >= total { return true }
        if let requestedEnd = request.requestedEnd, request.offset >= requestedEnd { return true }
        return false
    }

    /// Responds with `bytes`, which start at `request.offset`, never past the requested end.
    private func deliver(_ bytes: Data, to request: PendingRequest) {
        var part = bytes
        if let requestedEnd = request.requestedEnd {
            let room = requestedEnd - request.offset
            guard room > 0 else { return }
            if Int64(part.count) > room {
                part = part.prefix(Int(room))
            }
        }
        request.loadingRequest.dataRequest?.respond(with: part)
        request.offset += Int64(part.count)
    }

    private func finish(_ request: PendingRequest, error: Error? = nil) {
        pending.removeValue(forKey: ObjectIdentifier(request.loadingRequest))
        guard !request.loadingRequest.isCancelled else { return }
        if let error = error {
            request.loadingRequest.finishLoading(with: error)
        } else {
            request.loadingRequest.finishLoading()
        }
    }

    private func fillContentInfoIfKnown(_ request: PendingRequest) {
        guard let info = request.loadingRequest.contentInformationRequest,
              let length = contentLength
        else { return }
        fillContentInfo(info, length: length, contentType: contentType)
    }

    // MARK: - One connection per request (seeks, video, fill failures)

    private func startDirectFetch(for request: PendingRequest) {
        var endInclusive = request.offset + Self.chunkBytes - 1
        if let requestedEnd = request.requestedEnd {
            endInclusive = min(endInclusive, requestedEnd - 1)
        }
        if let total = contentLength, total > 0 {
            endInclusive = min(endInclusive, total - 1)
        }
        guard endInclusive >= request.offset else {
            finish(request)
            return
        }
        let fetch = RangeFetch(start: request.offset, endInclusive: endInclusive)
        request.fetch = fetch
        let key = ObjectIdentifier(request.loadingRequest)
        begin(
            fetch,
            isCurrent: { [weak self, weak request, weak fetch] in
                guard let request = request, let fetch = fetch else { return false }
                return self?.pending[key] === request && request.fetch === fetch
            },
            onResponse: { [weak self] in self?.fillContentInfoIfKnown(request) },
            onBytes: { [weak self] offset, bytes in
                guard let self = self else { return }
                self.appendToBuffer(offset: offset, data: bytes)
                if request.loadingRequest.dataRequest != nil {
                    self.deliver(bytes, to: request)
                }
                if self.isSatisfied(request) {
                    fetch.task?.cancel()
                    self.finish(request)
                    self.startFillIfNeeded()
                }
            },
            onComplete: { [weak self] error in
                guard let self = self else { return }
                request.fetch = nil
                let progressed = fetch.cursor?.deliveredAny ?? false
                if fetch.isEndOfStream || (error == nil && !progressed) {
                    self.finish(request)
                } else if let error = error, !progressed {
                    self.finish(request, error: error)
                } else {
                    // The chunk ended, or broke off part-way: go on from the new offset.
                    self.startFillIfNeeded()
                    self.serve(request)
                }
            }
        )
    }

    // MARK: - Background fill (audio only)

    private func startFillIfNeeded() {
        guard let buffer = tempBuffer, fill == nil, !fillDisabled, !buffer.isClosed,
              !isCancelled, !isFullyLoaded
        else { return }
        let start = buffer.contiguousBytes
        var endInclusive = start + Self.chunkBytes - 1
        if let total = contentLength {
            guard total <= Self.maxCachedStreamBytes, start < total else { return }
            endInclusive = min(endInclusive, total - 1)
        }
        let fetch = RangeFetch(start: start, endInclusive: endInclusive)
        fill = fetch
        begin(
            fetch,
            isCurrent: { [weak self, weak fetch] in
                guard let fetch = fetch else { return false }
                return self?.fill === fetch
            },
            onResponse: { [weak self] in
                guard let self = self else { return }
                guard let total = self.contentLength, total > 0,
                      total <= Self.maxCachedStreamBytes
                else {
                    self.stopFilling()
                    return
                }
                self.servePending()
            },
            onBytes: { [weak self] offset, bytes in
                guard let self = self else { return }
                self.appendToBuffer(offset: offset, data: bytes)
                if self.tempBuffer?.isClosed ?? true {
                    self.stopFilling() // The temporary file failed (disk full).
                    return
                }
                self.servePending()
            },
            onComplete: { [weak self] _ in
                guard let self = self else { return }
                self.fill = nil
                if fetch.cursor?.deliveredAny ?? false {
                    // The chunk ended, or broke off part-way: go on from the new frontier.
                    self.startFillIfNeeded()
                }
                // After a failure without progress the waiting requests fetch for themselves, and
                // the first one that succeeds starts the fill again.
                self.servePending()
            }
        )
    }

    /// Ends the fill for good; requests waiting on it fetch for themselves.
    private func stopFilling() {
        fillDisabled = true
        fill?.task?.cancel()
        fill = nil
        servePending()
    }

    private func appendToBuffer(offset: Int64, data: Data) {
        guard let buffer = tempBuffer, let total = contentLength,
              total > 0, total <= Self.maxCachedStreamBytes,
              buffer.append(offset: offset, data: data, totalLength: total)
        else { return }
        let notify: (() -> Void)? = withLock {
            guard !cancelled, !fullyLoaded else { return nil }
            fullyLoaded = true
            return onFullyLoadedCallback
        }
        notify?()
    }

    // MARK: - Transport

    /// Starts `fetch`. The handlers run on `queue`, in order, and only while `isCurrent` holds.
    private func begin(
        _ fetch: RangeFetch,
        isCurrent: @escaping () -> Bool,
        onResponse: @escaping () -> Void,
        onBytes: @escaping (_ offset: Int64, _ bytes: Data) -> Void,
        onComplete: @escaping (Error?) -> Void
    ) {
        var request = URLRequest(url: resolvedURL)
        request.httpMethod = "GET"
        request.setValue("bytes=\(fetch.start)-\(fetch.endInclusive)", forHTTPHeaderField: "Range")
        request.setValue("identity", forHTTPHeaderField: "Accept-Encoding")
        for (key, value) in Self.headersForGooglevideoUrl(originalURL.absoluteString) {
            request.setValue(value, forHTTPHeaderField: key)
        }
        let task = Self.sharedSession.dataTask(with: request)
        fetch.task = task
        let queue = self.queue
        Self.sharedDelegate.register(
            task: task,
            originalURL: originalURL,
            handlers: IosGooglevideoSharedSessionDelegate.Handlers(
                onResponse: { [weak self] response in
                    queue.async {
                        guard let self = self, isCurrent() else { return }
                        if self.accept(response, for: fetch) {
                            onResponse()
                        } else {
                            fetch.task?.cancel()
                        }
                    }
                },
                onData: { data in
                    queue.async {
                        guard isCurrent(), let part = fetch.cursor?.take(data) else { return }
                        onBytes(part.offset, part.bytes)
                    }
                },
                onComplete: { error in
                    queue.async {
                        guard isCurrent() else { return }
                        onComplete(fetch.refusal ?? error)
                    }
                }
            )
        )
        task.resume()
    }

    private func accept(_ response: URLResponse, for fetch: RangeFetch) -> Bool {
        guard let http = response as? HTTPURLResponse else {
            fetch.refusal = NSError(domain: NSURLErrorDomain, code: NSURLErrorBadServerResponse)
            return false
        }
        guard http.statusCode == 200 || http.statusCode == 206 else {
            fetch.isEndOfStream = http.statusCode == 416
            fetch.refusal = NSError(
                domain: "AzuroseGooglevideo",
                code: http.statusCode,
                userInfo: [NSLocalizedDescriptionKey: "HTTP \(http.statusCode)"]
            )
            return false
        }
        if let finalURL = http.url,
           finalURL.scheme?.lowercased() == "https",
           let host = finalURL.host?.lowercased(),
           host == "googlevideo.com" || host.hasSuffix(".googlevideo.com")
        {
            resolvedURL = finalURL
        }
        if let total = Self.parseTotalLength(http: http), total > 0 {
            contentLength = total
        }
        contentType = resolvedContentType(from: http)
        fetch.cursor = IosStreamRangeCursor(start: fetch.start, statusCode: http.statusCode)
        return true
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

    private static func parseTotalLength(http: HTTPURLResponse) -> Int64? {
        for (k, v) in http.allHeaderFields {
            if let key = k as? String, key.caseInsensitiveCompare("Content-Range") == .orderedSame,
               let str = v as? String, let total = parseContentRangeTotal(str)
            {
                return total
            }
        }
        if http.statusCode == 200, http.expectedContentLength > 0 {
            return http.expectedContentLength
        }
        return nil
    }

    private func withLock<T>(_ body: () -> T) -> T {
        lock.lock()
        defer { lock.unlock() }
        return body()
    }
}
