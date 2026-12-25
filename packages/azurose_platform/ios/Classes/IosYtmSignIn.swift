import Foundation
#if canImport(UIKit) && canImport(WebKit)
import UIKit
import WebKit
#endif

/// Pure navigation and cookie policy for `IosYtmSignInController`, kept free of UIKit/WebKit
/// imports so it can be unit-tested on both macOS and Linux.
enum IosYtmSignInPolicy {
    static let musicHost = "music.youtube.com"

    static func isHttpsNavigable(_ scheme: String?) -> Bool {
        scheme?.lowercased() == "https"
    }

    static func isAllowedNavigation(_ url: URL?) -> Bool {
        guard let url else { return false }
        if isHttpsNavigable(url.scheme) { return true }
        return url.absoluteString.lowercased() == "about:blank"
    }

    static func matchesYoutubeMusicDomain(_ domain: String) -> Bool {
        let normalized = domain.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        let bare = normalized.hasPrefix(".") ? String(normalized.dropFirst()) : normalized
        return bare == "youtube.com" || bare == musicHost || musicHost.hasSuffix("." + bare)
    }

    static func buildYoutubeCookieHeader(from cookies: [HTTPCookie]) -> String {
        // Order broader domains (`.youtube.com`) before more specific ones (`music.youtube.com`)
        // so host-specific cookies win on duplicate names, matching RFC 6265 / CookieManager.
        let eligible = cookies.filter { cookie in
            guard matchesYoutubeMusicDomain(cookie.domain) else { return false }
            if let expires = cookie.expiresDate, expires < Date() { return false }
            guard cookie.path.isEmpty || cookie.path == "/" else { return false }
            guard !cookie.name.isEmpty, !cookie.value.isEmpty else { return false }
            let hasControl = cookie.name.unicodeScalars.contains { $0.value < 0x20 || $0.value == 0x7F }
                || cookie.value.unicodeScalars.contains { $0.value < 0x20 || $0.value == 0x7F }
            return !hasControl
        }.sorted { lhs, rhs in
            let lLen = lhs.domain.trimmingCharacters(in: CharacterSet(charactersIn: ".")).count
            let rLen = rhs.domain.trimmingCharacters(in: CharacterSet(charactersIn: ".")).count
            return lLen < rLen
        }
        var latestByName: [String: String] = [:]
        var order: [String] = []
        for cookie in eligible {
            if latestByName[cookie.name] == nil {
                order.append(cookie.name)
            }
            latestByName[cookie.name] = cookie.value
        }
        return order.compactMap { name in
            guard let value = latestByName[name] else { return nil }
            return "\(name)=\(value)"
        }.joined(separator: "; ")
    }

    static func hasSignedInCookie(_ header: String) -> Bool {
        header.contains("SAPISID=")
            || header.contains("__Secure-3PAPISID=")
            || header.contains("__Secure-1PAPISID=")
    }
}

#if canImport(UIKit) && canImport(WebKit)
/// In-app Google sign-in for YouTube Music on iOS, mirroring Android's `YtmSignInActivity`.
///
/// Uses a non-persistent `WKWebsiteDataStore` so cookies, local storage and caches are wiped as
/// soon as the modal closes. Only HTTPS navigations stay inside the WebView (blocking custom
/// schemes like `youtube://` that would jump out to the YouTube app). Raw cookie values are only
/// returned through the completion callback and are never logged.
///
/// Main thread only.
final class IosYtmSignInController: UIViewController, WKNavigationDelegate, WKUIDelegate,
    UIAdaptivePresentationControllerDelegate
{
    private static let startURL = URL(
        string: "https://accounts.google.com/ServiceLogin?ltmpl=music&service=youtube&hl=en&continue=https%3A%2F%2Fmusic.youtube.com%2F"
    )!
    private static let safariMobileUserAgent =
        "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1"
    /// `_WKNavigationActionPolicyAllowWithoutTryingAppLink`: keeps HTTPS redirects like
    /// `https://music.youtube.com/` inside the WebView instead of handing off to the installed
    /// YouTube Music app via iOS Universal Links.
    private static let allowWithoutUniversalLink: WKNavigationActionPolicy =
        WKNavigationActionPolicy(rawValue: WKNavigationActionPolicy.allow.rawValue + 2) ?? .allow
    private static let musicHost = "music.youtube.com"
    private static let captureHosts: Set<String> = [
        "music.youtube.com",
        "www.youtube.com",
        "m.youtube.com",
    ]

    private let completion: (String?) -> Void
    private var finished = false
    private var capturing = false

    private let dataStore = WKWebsiteDataStore.nonPersistent()
    private var webView: WKWebView!
    private let hostLabel = UILabel()
    private let statusLabel = UILabel()
    private let progressView = UIProgressView(progressViewStyle: .bar)
    private var progressObservation: NSKeyValueObservation?

    init(completion: @escaping (String?) -> Void) {
        self.completion = completion
        super.init(nibName: nil, bundle: nil)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    deinit {
        progressObservation?.invalidate()
        wipeSession()
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .systemBackground

        navigationItem.leftBarButtonItem = UIBarButtonItem(
            barButtonSystemItem: .cancel,
            target: self,
            action: #selector(handleCancel)
        )
        navigationItem.rightBarButtonItem = UIBarButtonItem(
            barButtonSystemItem: .done,
            target: self,
            action: #selector(handleDone)
        )

        let titleLabel = UILabel()
        titleLabel.text = "Sign in to YouTube Music"
        titleLabel.font = .preferredFont(forTextStyle: .headline)
        titleLabel.textAlignment = .center

        hostLabel.font = .preferredFont(forTextStyle: .caption2)
        hostLabel.textColor = .secondaryLabel
        hostLabel.textAlignment = .center
        hostLabel.lineBreakMode = .byTruncatingMiddle

        let titleStack = UIStackView(arrangedSubviews: [titleLabel, hostLabel])
        titleStack.axis = .vertical
        titleStack.alignment = .center
        titleStack.spacing = 1
        navigationItem.titleView = titleStack

        statusLabel.text = "Sign in with your Google account. Cookies stay on this device only."
        statusLabel.font = .preferredFont(forTextStyle: .caption1)
        statusLabel.textColor = .secondaryLabel
        statusLabel.numberOfLines = 2
        statusLabel.translatesAutoresizingMaskIntoConstraints = false

        progressView.translatesAutoresizingMaskIntoConstraints = false
        progressView.isHidden = true

        let config = WKWebViewConfiguration()
        config.websiteDataStore = dataStore
        config.defaultWebpagePreferences.allowsContentJavaScript = true

        let web = WKWebView(frame: .zero, configuration: config)
        // Set a clean Safari mobile User-Agent without duplicating `Mobile/15E148`.
        web.customUserAgent = Self.safariMobileUserAgent
        web.navigationDelegate = self
        web.uiDelegate = self
        web.allowsBackForwardNavigationGestures = true
        web.translatesAutoresizingMaskIntoConstraints = false
        self.webView = web

        view.addSubview(statusLabel)
        view.addSubview(progressView)
        view.addSubview(web)

        let guide = view.safeAreaLayoutGuide
        NSLayoutConstraint.activate([
            statusLabel.topAnchor.constraint(equalTo: guide.topAnchor, constant: 6),
            statusLabel.leadingAnchor.constraint(equalTo: guide.leadingAnchor, constant: 16),
            statusLabel.trailingAnchor.constraint(equalTo: guide.trailingAnchor, constant: -16),

            progressView.topAnchor.constraint(equalTo: statusLabel.bottomAnchor, constant: 6),
            progressView.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            progressView.trailingAnchor.constraint(equalTo: view.trailingAnchor),

            web.topAnchor.constraint(equalTo: progressView.bottomAnchor),
            web.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            web.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            web.bottomAnchor.constraint(equalTo: view.bottomAnchor),
        ])

        progressObservation = web.observe(\.estimatedProgress, options: [.new]) { [weak self] view, _ in
            DispatchQueue.main.async {
                guard let self = self else { return }
                let value = Float(view.estimatedProgress)
                self.progressView.isHidden = value >= 1.0
                self.progressView.setProgress(value, animated: true)
            }
        }

        web.load(URLRequest(url: Self.startURL))
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        if isBeingDismissed || navigationController?.isBeingDismissed == true {
            finish(with: nil)
        }
    }

    func presentationControllerDidDismiss(_ presentationController: UIPresentationController) {
        finish(with: nil)
    }

    @objc private func handleCancel() {
        dismissAndFinish(with: nil)
    }

    @objc private func handleDone() {
        captureCookies(manual: true)
    }

    // MARK: - WKNavigationDelegate

    func webView(
        _ webView: WKWebView,
        decidePolicyFor navigationAction: WKNavigationAction,
        decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
    ) {
        let url = navigationAction.request.url
        guard IosYtmSignInPolicy.isAllowedNavigation(url) else {
            decisionHandler(.cancel)
            return
        }
        decisionHandler(Self.allowWithoutUniversalLink)
    }

    func webView(
        _ webView: WKWebView,
        didReceiveServerRedirectForProvisionalNavigation navigation: WKNavigation!
    ) {
        updateHost(webView.url)
    }

    func webView(_ webView: WKWebView, didStartProvisionalNavigation navigation: WKNavigation!) {
        updateHost(webView.url)
    }

    func webView(_ webView: WKWebView, didCommit navigation: WKNavigation!) {
        updateHost(webView.url)
        checkForCapture(webView.url)
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        updateHost(webView.url)
        checkForCapture(webView.url)
        // WebKit's Network Process occasionally flushes cookies into WKHTTPCookieStore a beat
        // after `didFinish`; run one delayed check if still on a YouTube Music host.
        if let url = webView.url {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { [weak self] in
                guard let self = self, !self.finished else { return }
                self.checkForCapture(url)
            }
        }
    }

    func webView(
        _ webView: WKWebView,
        didFailProvisionalNavigation navigation: WKNavigation!,
        withError error: Error
    ) {
        let nsError = error as NSError
        if nsError.domain == NSURLErrorDomain && nsError.code == NSURLErrorCancelled {
            return
        }
        IosDiagnostics.note("ytm-signin: provisional load failed, \(IosDiagnostics.describe(error))")
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        IosDiagnostics.note("ytm-signin: web content process terminated, reloading")
        webView.reload()
    }

    // MARK: - WKUIDelegate

    func webView(
        _ webView: WKWebView,
        createWebViewWith configuration: WKWebViewConfiguration,
        for navigationAction: WKNavigationAction,
        windowFeatures: WKWindowFeatures
    ) -> WKWebView? {
        if let url = navigationAction.request.url,
           IosYtmSignInPolicy.isHttpsNavigable(url.scheme)
        {
            webView.load(navigationAction.request)
        }
        return nil
    }

    // MARK: - Cookie capture

    private func updateHost(_ url: URL?) {
        hostLabel.text = url?.host?.lowercased() ?? ""
    }

    private func checkForCapture(_ url: URL?) {
        guard let url,
              Self.isHttpsNavigable(url.scheme),
              let host = url.host?.lowercased(),
              Self.captureHosts.contains(host)
        else { return }
        captureCookies(manual: false)
    }

    private func captureCookies(manual: Bool) {
        guard !capturing && !finished else { return }
        capturing = true
        dataStore.httpCookieStore.getAllCookies { [weak self] cookies in
            DispatchQueue.main.async {
                guard let self = self, !self.finished else { return }
                let header = Self.buildYoutubeCookieHeader(from: cookies)
                if Self.hasSignedInCookie(header) {
                    IosDiagnostics.note("ytm-signin: captured signed-in cookies (len=\(header.count))")
                    self.dismissAndFinish(with: header)
                } else {
                    self.capturing = false
                    if manual {
                        self.statusLabel.text =
                            "Finish signing in to YouTube Music first, then tap Done."
                    }
                }
            }
        }
    }

    private func dismissAndFinish(with cookieHeader: String?) {
        guard !finished else { return }
        // Deliver the result BEFORE dismissing: UIKit invokes `viewDidDisappear`
        // (with `isBeingDismissed == true`) before the `dismiss(animated:completion:)`
        // callback runs, which previously caused `viewDidDisappear` to call `finish(with: nil)`
        // first and drop the captured cookies.
        finish(with: cookieHeader)
        let dismissTarget = navigationController ?? self
        dismissTarget.dismiss(animated: true, completion: nil)
    }

    private func finish(with cookieHeader: String?) {
        guard !finished else { return }
        finished = true
        if cookieHeader == nil {
            IosDiagnostics.note("ytm-signin: dismissed without cookies")
        }
        wipeSession()
        completion(cookieHeader)
    }

    private func wipeSession() {
        let types = WKWebsiteDataStore.allWebsiteDataTypes()
        dataStore.removeData(ofTypes: types, modifiedSince: .distantPast) {}
    }

    // MARK: - Pure helpers (unit-tested via IosYtmSignInPolicy)

    static func isHttpsNavigable(_ scheme: String?) -> Bool {
        IosYtmSignInPolicy.isHttpsNavigable(scheme)
    }

    static func matchesYoutubeMusicDomain(_ domain: String) -> Bool {
        IosYtmSignInPolicy.matchesYoutubeMusicDomain(domain)
    }

    static func buildYoutubeCookieHeader(from cookies: [HTTPCookie]) -> String {
        IosYtmSignInPolicy.buildYoutubeCookieHeader(from: cookies)
    }

    static func hasSignedInCookie(_ header: String) -> Bool {
        IosYtmSignInPolicy.hasSignedInCookie(header)
    }

    /// Presents the sign-in flow modally from `presenter`.
    static func present(from presenter: UIViewController, completion: @escaping (String?) -> Void) {
        let controller = IosYtmSignInController(completion: completion)
        let nav = UINavigationController(rootViewController: controller)
        nav.modalPresentationStyle = .pageSheet
        nav.presentationController?.delegate = controller
        presenter.present(nav, animated: true, completion: nil)
    }
}
#endif
