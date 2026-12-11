package dev.okarin.azurose.online.ytm

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.os.Bundle
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebStorage
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.lifecycleScope
import dev.okarin.azurose.ui.components.HintIconButton
import dev.okarin.azurose.ui.icons.AppIcons
import dev.okarin.azurose.ui.theme.AzuroseTheme
import dev.okarin.azurose.ui.theme.CoverColors
import dev.okarin.azurose.ui.theme.Space
import dev.okarin.azurose.ui.theme.ThemePrefs
import dev.okarin.azurose.ui.theme.resolveTheme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * In-app Google sign-in for YouTube Music. Uses the device WebView's real Chromium User-Agent
 * with only the WebView markers removed (spoofing Firefox triggers Google's security block), keeps
 * navigation on HTTPS so regional/SSO flows work without jumping to Play Store or the YouTube Music
 * app, and wipes the WebView session as soon as cookies are saved in [YtmAuthStore].
 */
class YtmLoginActivity : ComponentActivity() {
    private var webView: WebView? = null
    private var savedWebState: Bundle? = null
    private var capturing by mutableStateOf(false)
    private var error by mutableStateOf<String?>(null)
    private var loading by mutableStateOf(true)

    @OptIn(ExperimentalMaterial3Api::class)
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (savedInstanceState == null) {
            wipeWebSession()
        } else {
            savedWebState = savedInstanceState
        }
        setContent {
            val scheme = remember { ThemePrefs.read(this) }
            val dark = isSystemInDarkTheme()
            AzuroseTheme(resolveTheme(scheme, dark, CoverColors())) {
                BackHandler {
                    val wv = webView
                    if (wv != null && wv.canGoBack()) wv.goBack() else cancel()
                }
                Scaffold(
                    topBar = {
                        TopAppBar(
                            title = { Text("Sign in to YouTube Music") },
                            navigationIcon = {
                                HintIconButton(AppIcons.Close, "Cancel", onClick = ::cancel)
                            },
                            actions = {
                                TextButton(onClick = { capture(manual = true) }, enabled = !capturing) {
                                    Text("Done")
                                }
                            },
                        )
                    },
                ) { padding ->
                    Column(Modifier.fillMaxSize().padding(padding)) {
                        Text(
                            error ?: "Sign in with your Google account. Azurose keeps cookies on this " +
                                "device only and never includes them in backups.",
                            style = MaterialTheme.typography.bodySmall,
                            color = if (error != null) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.fillMaxWidth().padding(horizontal = Space.Gutter, vertical = Space.S),
                        )
                        if (loading) LinearProgressIndicator(Modifier.fillMaxWidth())
                        Box(Modifier.fillMaxSize()) {
                            AndroidView(factory = ::createWebView, modifier = Modifier.fillMaxSize())
                        }
                    }
                }
            }
        }
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun createWebView(ctx: Context): WebView = WebView(ctx).apply {
        layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
        settings.javaScriptEnabled = true
        settings.domStorageEnabled = true
        settings.userAgentString = browserUserAgent(WebSettings.getDefaultUserAgent(ctx))
        val cm = CookieManager.getInstance()
        cm.setAcceptCookie(true)
        cm.setAcceptThirdPartyCookies(this, true)
        webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean =
                !isHttpsNavigable(request.url.scheme)

            override fun onPageStarted(view: WebView, url: String?, favicon: Bitmap?) {
                loading = true
            }

            override fun doUpdateVisitedHistory(view: WebView, url: String?, isReload: Boolean) {
                super.doUpdateVisitedHistory(view, url, isReload)
                checkUrlForCapture(url)
            }

            override fun onPageFinished(view: WebView, url: String?) {
                loading = false
                checkUrlForCapture(url)
            }
        }
        val restored = savedWebState?.let { restoreState(it) != null } == true
        savedWebState = null
        if (!restored) loadUrl(START_URL)
        webView = this
    }

    private fun checkUrlForCapture(url: String?) {
        val host = url?.let { runCatching { Uri.parse(it).host?.lowercase() }.getOrNull() } ?: return
        if (host in CAPTURE_HOSTS) capture(manual = false)
    }

    /** Saves cookies once `music.youtube.com` holds a signed-in session (or user taps Done). */
    private fun capture(manual: Boolean) {
        if (capturing) return
        val cm = CookieManager.getInstance()
        cm.flush()
        val cookies = cm.getCookie("https://$MUSIC_HOST").orEmpty()
        if (!cookies.contains("SAPISID=") && !cookies.contains("__Secure-3PAPISID=")) {
            if (manual) error = "Finish signing in to YouTube Music first, then tap Done."
            return
        }
        capturing = true
        error = null
        lifecycleScope.launch {
            val failure = withContext(Dispatchers.IO) { YtmCookieImport.signIn(cookies) }
            if (failure == null) {
                wipeWebSession()
                setResult(RESULT_OK)
                finish()
            } else {
                error = failure
                capturing = false
            }
        }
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

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        webView?.saveState(outState)
    }

    override fun onDestroy() {
        if (isFinishing) wipeWebSession()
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

        /** Strips WebView markers while keeping the device's genuine Chromium version string. */
        internal fun browserUserAgent(defaultUa: String): String =
            defaultUa.replace("; wv)", ")").replace(VERSION_TOKEN, "")

        /** Keeps all https sign-in / SSO hops in-app while blocking `intent://` or app-store escapes. */
        internal fun isHttpsNavigable(scheme: String?): Boolean =
            scheme.equals("https", ignoreCase = true)

        fun intent(context: Context): Intent = Intent(context, YtmLoginActivity::class.java)
    }
}
