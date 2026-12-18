package dev.okarin.azurose.platform

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import android.webkit.CookieManager
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebStorage
import android.webkit.WebView
import android.webkit.WebViewClient

/**
 * In-app Google sign-in for YouTube Music (WP10.2c), ported from the legacy Android
 * `YtmLoginActivity` without Compose. The device WebView's genuine Chromium User-Agent is
 * kept with only the WebView markers removed (spoofing Firefox triggers Google's security
 * block), navigation stays on HTTPS so regional/SSO flows stay in-app, and the session is
 * wiped as soon as the cookie header is returned (and on cancel/destroy).
 *
 * The cookie header is returned through the Activity result only; it is never logged and
 * never shown to the user. The Dart side forwards it straight to the engine's
 * `ytmImportCookiesHeader` command.
 */
class YtmSignInActivity : Activity() {
    private var webView: WebView? = null
    private var savedWebState: Bundle? = null
    private var status: TextView? = null
    private var progress: ProgressBar? = null
    private var capturing = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null) {
            wipeWebSession()
        } else {
            savedWebState = savedInstanceState
        }
        setContentView(buildContent())
        status?.text = "Sign in with your Google account. Cookies stay on this device only."
    }

    private fun buildContent(): View {
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            )
        }
        val header = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            )
        }
        val cancel = Button(this).apply {
            text = "Cancel"
            setOnClickListener { cancel() }
        }
        val title = TextView(this).apply {
            text = "Sign in to YouTube Music"
            textSize = 18f
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            setPadding(16, 0, 16, 0)
        }
        val done = Button(this).apply {
            text = "Done"
            setOnClickListener { capture(manual = true) }
        }
        header.addView(cancel)
        header.addView(title)
        header.addView(done)
        root.addView(header)

        val statusLabel = TextView(this).apply {
            textSize = 12f
            setPadding(24, 8, 24, 8)
        }
        status = statusLabel
        root.addView(statusLabel)

        val bar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            isIndeterminate = true
            visibility = View.VISIBLE
        }
        progress = bar
        root.addView(bar)

        val view = createWebView()
        root.addView(
            view,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                0,
                1f,
            ),
        )
        return root
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun createWebView(): WebView = WebView(this).apply {
        layoutParams = LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.MATCH_PARENT,
        )
        settings.javaScriptEnabled = true
        settings.domStorageEnabled = true
        settings.userAgentString = browserUserAgent(WebSettings.getDefaultUserAgent(this@YtmSignInActivity))
        val cm = CookieManager.getInstance()
        cm.setAcceptCookie(true)
        cm.setAcceptThirdPartyCookies(this, true)
        webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean =
                !isHttpsNavigable(request.url.scheme)

            override fun onPageStarted(view: WebView, url: String?, favicon: Bitmap?) {
                setLoading(true)
            }

            override fun doUpdateVisitedHistory(view: WebView, url: String?, isReload: Boolean) {
                super.doUpdateVisitedHistory(view, url, isReload)
                checkUrlForCapture(url)
            }

            override fun onPageFinished(view: WebView, url: String?) {
                setLoading(false)
                checkUrlForCapture(url)
            }
        }
        val restored = savedWebState?.let { restoreState(it) != null } == true
        savedWebState = null
        if (!restored) {
            loadUrl(START_URL)
        }
        webView = this
    }

    private fun setLoading(loading: Boolean) {
        progress?.visibility = if (loading) View.VISIBLE else View.GONE
    }

    private fun checkUrlForCapture(url: String?) {
        val host = url?.let { runCatching { Uri.parse(it).host?.lowercase() }.getOrNull() } ?: return
        if (host in CAPTURE_HOSTS) {
            capture(manual = false)
        }
    }

    /** Returns the signed-in cookie header once `music.youtube.com` holds a session. */
    private fun capture(manual: Boolean) {
        if (capturing) {
            return
        }
        val cm = CookieManager.getInstance()
        cm.flush()
        val cookies = cm.getCookie("https://$MUSIC_HOST").orEmpty()
        if (!cookies.contains("SAPISID=") && !cookies.contains("__Secure-3PAPISID=")) {
            if (manual) {
                status?.text = "Finish signing in to YouTube Music first, then tap Done."
            }
            return
        }
        capturing = true
        wipeWebSession()
        setResult(RESULT_OK, Intent().putExtra(EXTRA_COOKIE_HEADER, cookies))
        finish()
    }

    private fun cancel() {
        setResult(RESULT_CANCELED)
        finish()
    }

    /** Clears every cookie and web storage of the app's WebView profile. */
    private fun wipeWebSession() {
        CookieManager.getInstance().apply {
            removeAllCookies(null)
            flush()
        }
        WebStorage.getInstance().deleteAllData()
        webView?.apply {
            clearCache(true)
            clearHistory()
        }
    }

    @Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")
    override fun onBackPressed() {
        val view = webView
        if (view != null && view.canGoBack()) {
            view.goBack()
        } else {
            cancel()
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        webView?.saveState(outState)
    }

    override fun onDestroy() {
        if (isFinishing) {
            wipeWebSession()
        }
        webView?.apply {
            stopLoading()
            (parent as? ViewGroup)?.removeView(this)
            destroy()
        }
        webView = null
        super.onDestroy()
    }

    companion object {
        private const val MUSIC_HOST = "music.youtube.com"
        private val CAPTURE_HOSTS = setOf(MUSIC_HOST, "www.youtube.com", "m.youtube.com")
        private const val START_URL =
            "https://accounts.google.com/ServiceLogin?ltmpl=music&service=youtube&hl=en&continue=https%3A%2F%2Fmusic.youtube.com%2F"
        private val VERSION_TOKEN = Regex("""Version/\d+(?:\.\d+)*\s+""")

        /** Result extra carrying the raw cookie header (never logged or rendered). */
        const val EXTRA_COOKIE_HEADER = "dev.okarin.azurose.ytm.COOKIE_HEADER"

        /** Strips WebView markers while keeping the device's genuine Chromium version string. */
        internal fun browserUserAgent(defaultUa: String): String =
            defaultUa.replace("; wv)", ")").replace(VERSION_TOKEN, "")

        /** Keeps all https sign-in / SSO hops in-app while blocking `intent://` or app-store escapes. */
        internal fun isHttpsNavigable(scheme: String?): Boolean =
            scheme.equals("https", ignoreCase = true)

        fun intent(context: Context): Intent = Intent(context, YtmSignInActivity::class.java)
    }
}
