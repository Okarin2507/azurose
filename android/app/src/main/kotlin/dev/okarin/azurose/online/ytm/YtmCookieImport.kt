package dev.okarin.azurose.online.ytm

import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.OpenableColumns
import androidx.core.content.IntentCompat
import java.io.ByteArrayOutputStream
import java.io.InputStream

/**
 * Signing in with the user's own browser: Android never lets one app read another app's cookies,
 * so the user signs in to YouTube Music in their browser, exports the cookies (`cookies.txt` or the
 * `Cookie` header) and hands them to Azurose by sharing, picking the file or pasting. Blocking calls.
 */
object YtmCookieImport {
    /** Largest cookies.txt accepted (the Rust parser has the same cap). */
    const val MAX_BYTES = 2 * 1024 * 1024

    const val MUSIC_URL = "https://music.youtube.com"

    /** Cookies extracted from an `ACTION_SEND` share intent. [toString] never prints [text]. */
    class SharedCookies(val text: String, val label: String?) {
        override fun toString(): String = "SharedCookies(label=$label)"
    }

    /** Reads a picked or shared cookies file; null when unreadable, not a content URI or too large. */
    fun readText(context: Context, uri: Uri): String? {
        if (uri.scheme != ContentResolver.SCHEME_CONTENT) return null
        return runCatching {
            context.contentResolver.openInputStream(uri)?.use { input ->
                val bytes = input.readAtMost(MAX_BYTES + 1)
                if (bytes.size > MAX_BYTES) null else bytes.toString(Charsets.UTF_8)
            }
        }.getOrNull()
    }

    /** Returns the display name of a shared/picked content URI, or null when unavailable. */
    fun readDisplayName(context: Context, uri: Uri): String? {
        if (uri.scheme != ContentResolver.SCHEME_CONTENT) return null
        return runCatching {
            context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
                val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (idx >= 0 && cursor.moveToFirst()) cursor.getString(idx)?.takeIf { it.isNotBlank() } else null
            }
        }.getOrNull()
    }

    /** Extracts shared cookies text (either a file stream or plain text) from an `ACTION_SEND` intent. */
    fun readShared(context: Context, intent: Intent): SharedCookies? {
        if (intent.action != Intent.ACTION_SEND) return null
        val streamUri = IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java)
            ?: intent.clipData?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.uri
        if (streamUri != null) {
            val text = readText(context, streamUri)?.takeIf { it.isNotBlank() } ?: return null
            return SharedCookies(text, readDisplayName(context, streamUri))
        }
        val raw = intent.getStringExtra(Intent.EXTRA_TEXT)?.takeIf { it.isNotBlank() } ?: return null
        if (raw.toByteArray(Charsets.UTF_8).size > MAX_BYTES) return null
        return SharedCookies(raw, null)
    }

    /** Saves the cookies as the account. Returns an error to show, or null when signed in. */
    fun signIn(raw: String): String? = try {
        Ytm.auth.signIn(raw)
        Ytm.resolver.clear()
        null
    } catch (e: Exception) {
        // Parser and store messages never contain cookie values.
        e.message ?: "These cookies cannot be used"
    }

    /**
     * Opens music.youtube.com in the default browser rather than the YouTube Music app (which
     * claims the link when installed): the session must live in a browser to be exported.
     * Returns false if no browser activity can handle the link.
     */
    fun openInBrowser(context: Context): Boolean {
        val target = Intent(Intent.ACTION_VIEW, Uri.parse(MUSIC_URL)).addCategory(Intent.CATEGORY_BROWSABLE)
        val probe = Intent(Intent.ACTION_VIEW, Uri.parse("https://example.com")).addCategory(Intent.CATEGORY_BROWSABLE)
        val browser = context.packageManager
            .resolveActivity(probe, PackageManager.MATCH_DEFAULT_ONLY)
            ?.activityInfo?.packageName
            // "android" is the system chooser: no default browser, let Android ask.
            ?.takeIf { it != "android" }
        if (browser != null) target.setPackage(browser)
        target.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (runCatching { context.startActivity(target) }.isSuccess) return true
        return runCatching { context.startActivity(target.setPackage(null)) }.isSuccess
    }

    /** `InputStream.readNBytes` is API 33+: read at most [max] bytes on any API level. */
    private fun InputStream.readAtMost(max: Int): ByteArray {
        val out = ByteArrayOutputStream()
        val buf = ByteArray(16 * 1024)
        while (out.size() < max) {
            val n = read(buf, 0, minOf(buf.size, max - out.size()))
            if (n < 0) break
            out.write(buf, 0, n)
        }
        return out.toByteArray()
    }
}
