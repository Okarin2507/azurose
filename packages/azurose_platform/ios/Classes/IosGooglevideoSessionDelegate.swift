import Foundation

/// Shared `URLSessionDataDelegate` for all `IosGooglevideoLoader` instances so HTTP/2 and TLS
/// connections are pooled process-wide without retaining individual loaders via `delegate: self`.
/// It hands every response part to the owning loader as it arrives.
final class IosGooglevideoSharedSessionDelegate: NSObject, URLSessionDataDelegate,
    @unchecked Sendable
{
    struct Handlers {
        let onResponse: (URLResponse) -> Void
        let onData: (Data) -> Void
        let onComplete: (Error?) -> Void
    }

    private let lock = NSLock()
    private var tasks: [Int: (origin: URL, handlers: Handlers)] = [:]

    func register(task: URLSessionTask, originalURL: URL, handlers: Handlers) {
        lock.lock()
        tasks[task.taskIdentifier] = (originalURL, handlers)
        lock.unlock()
    }

    private func entry(_ task: URLSessionTask) -> (origin: URL, handlers: Handlers)? {
        lock.lock()
        defer { lock.unlock() }
        return tasks[task.taskIdentifier]
    }

    func urlSession(
        _ session: URLSession,
        task: URLSessionTask,
        willPerformHTTPRedirection response: HTTPURLResponse,
        newRequest request: URLRequest,
        completionHandler: @escaping (URLRequest?) -> Void
    ) {
        // Never allow HTTPS → HTTP downgrades or off-origin redirects from googlevideo.com.
        guard let url = request.url,
              url.scheme?.lowercased() == "https",
              let host = url.host?.lowercased(),
              host == "googlevideo.com" || host.hasSuffix(".googlevideo.com")
        else {
            completionHandler(nil)
            return
        }
        var redirected = request
        if let originURL = entry(task)?.origin ?? request.url {
            for (k, v) in IosGooglevideoLoader.headersForGooglevideoUrl(originURL.absoluteString) {
                redirected.setValue(v, forHTTPHeaderField: k)
            }
        }
        completionHandler(redirected)
    }

    func urlSession(
        _ session: URLSession,
        dataTask: URLSessionDataTask,
        didReceive response: URLResponse,
        completionHandler: @escaping (URLSession.ResponseDisposition) -> Void
    ) {
        entry(dataTask)?.handlers.onResponse(response)
        completionHandler(.allow)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        entry(dataTask)?.handlers.onData(data)
    }

    func urlSession(
        _ session: URLSession,
        task: URLSessionTask,
        didCompleteWithError error: Error?
    ) {
        lock.lock()
        let done = tasks.removeValue(forKey: task.taskIdentifier)
        lock.unlock()
        done?.handlers.onComplete(error)
    }
}
