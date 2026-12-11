package dev.okarin.azurose.online.ytm

import android.content.Context
import java.io.File
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONObject
import uniffi.azurose_ffi.YtmCookiesInfo

/**
 * The YouTube Music sign-in: the `music.youtube.com` cookie header and its SAPISID.
 *
 * Kept in `noBackupFilesDir` (never in a backup ZIP, never in Android auto-backup — the app
 * disables it), readable by this app only. Nothing here is logged.
 */
class YtmAuthStore(context: Context) {
    /** A signed-in account. [toString] never prints the cookies. */
    class Account(
        val cookieHeader: String,
        val sapisid: String,
        val cookieCount: Int,
        /** Earliest cookie expiry, unix seconds; null when unknown (pasted header, WebView). */
        val expiresAt: Long?,
        /** When the cookies were saved, unix millis. */
        val savedAt: Long,
    ) {
        override fun toString(): String = "Account(cookies=$cookieCount, expiresAt=$expiresAt)"
    }

    private val file = File(File(context.noBackupFilesDir, "ytm"), "account.json")
    private val lock = Any()

    private val _account = MutableStateFlow(load())

    /** The signed-in account, or null when signed out. */
    val account: StateFlow<Account?> = _account.asStateFlow()

    private val _expired = MutableStateFlow(false)

    /** YouTube rejected the cookies: sign in again. Cleared by the next sign-in or sign-out. */
    val expired: StateFlow<Boolean> = _expired.asStateFlow()

    /** Bumped on every sign-in / sign-out, so stream caches keyed on it drop stale entries. */
    @Volatile
    var epoch: Int = 0
        private set

    val current: Account? get() = _account.value

    /**
     * Saves cookies from the in-app Google sign-in WebView, a `cookies.txt` export or a pasted
     * `Cookie:` header. Throws [uniffi.azurose_ffi.YtmFfiException] with a user-facing message
     * when they are unusable.
     */
    fun signIn(raw: String): Account {
        val account = YtmCookiesInfo.parse(raw).use { parsed ->
            Account(
                cookieHeader = parsed.cookieHeader(),
                sapisid = parsed.sapisid(),
                cookieCount = parsed.cookieCount().toInt(),
                expiresAt = parsed.expiresAt()?.toLong(),
                savedAt = System.currentTimeMillis(),
            )
        }
        synchronized(lock) {
            write(account)
            // Account first, epoch second: a reader that sees the new epoch also sees the new account.
            _account.value = account
            epoch++
            _expired.value = false
        }
        return account
    }

    fun signOut() {
        synchronized(lock) {
            file.delete()
            file.parentFile?.listFiles()?.forEach { if (it.name.endsWith(".tmp")) it.delete() }
            _account.value = null
            epoch++
            _expired.value = false
        }
    }

    /**
     * Called when a signed-in request is refused as unauthenticated. [requestEpoch] is the [epoch]
     * the request was signed under: a late answer for old cookies must not expire a newer sign-in.
     */
    fun markExpired(requestEpoch: Int) {
        synchronized(lock) {
            if (requestEpoch == epoch && _account.value != null) _expired.value = true
        }
    }

    private fun load(): Account? = runCatching {
        if (!file.isFile) return null
        val o = JSONObject(file.readText())
        val header = o.optString("cookieHeader")
        val sapisid = o.optString("sapisid")
        if (header.isBlank() || sapisid.isBlank()) return null
        Account(
            cookieHeader = header,
            sapisid = sapisid,
            cookieCount = o.optInt("cookieCount"),
            expiresAt = o.optLong("expiresAt", 0L).takeIf { it > 0 },
            savedAt = o.optLong("savedAt"),
        )
    }.getOrNull()

    private fun write(a: Account) {
        val dir = file.parentFile ?: return
        dir.mkdirs()
        val json = JSONObject()
            .put("cookieHeader", a.cookieHeader)
            .put("sapisid", a.sapisid)
            .put("cookieCount", a.cookieCount)
            .put("expiresAt", a.expiresAt ?: 0L)
            .put("savedAt", a.savedAt)
        val tmp = File(dir, "account.json.tmp")
        tmp.writeText(json.toString())
        // Owner-only, though the app sandbox already keeps other apps out.
        tmp.setReadable(false, false)
        tmp.setReadable(true, true)
        tmp.setWritable(false, false)
        tmp.setWritable(true, true)
        if (!tmp.renameTo(file)) {
            tmp.delete()
            error("could not save the YouTube Music sign-in")
        }
    }
}
