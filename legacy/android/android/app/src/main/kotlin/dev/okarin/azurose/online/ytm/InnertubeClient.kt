package dev.okarin.azurose.online.ytm

import android.os.SystemClock
import androidx.annotation.WorkerThread
import java.io.IOException
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import okio.Buffer
import org.json.JSONObject
import uniffi.azurose_ffi.ytmAuthorization
import uniffi.azurose_ffi.ytmIsAuthExpired
import uniffi.azurose_ffi.ytmVisitorId

/** Why a YouTube Music request failed; [message] is safe to show. */
class YtmException(val kind: Kind, message: String) : IOException(message) {
    enum class Kind { AuthExpired, NotFound, RateLimited, Offline, Malformed, Unplayable }
}

/**
 * Raw Innertube requests (blocking: call from a background thread). Returns response JSON text;
 * the Rust core (`ytm*` FFI functions) parses it.
 *
 * Mirrors the desktop `innertube.rs` / `innertube_http.rs`: WEB_REMIX for browsing (signed in when
 * an account is stored), VISIONOS for anonymous streams, ANDROID_MUSIC for timed lyrics.
 */
class InnertubeClient(private val auth: YtmAuthStore) {
    /** The WEB_REMIX visitor id with the [YtmAuthStore.epoch] it was learned under (dropped on sign-in/out). */
    @Volatile private var visitor: Pair<String, Int>? = null

    private fun visitorId(): String? = visitor?.takeIf { it.second == auth.epoch }?.first

    @Volatile private var anonVisitor: Pair<String, Long>? = null

    @Volatile private var remixVersion: String = YtmClients.webRemixVersion()

    // -- WEB_REMIX ------------------------------------------------------------------------------

    /**
     * `POST music.youtube.com/youtubei/v1/{endpoint}` with the WEB_REMIX context merged into [extra].
     *
     * On HTTP 400 the request is retried once with the long-lived fallback client version (the dated
     * one may be unknown to YouTube yet). The fallback only becomes the default if that retry worked
     * and the request was not a continuation (a 400 there is more likely a stale token than a bad version).
     */
    @WorkerThread
    fun postRemix(endpoint: String, extra: JSONObject, signed: Boolean = true): String {
        // Epoch before account: a sign-in in between makes the epoch older than the cookies, so a
        // late 401 can only be ignored, never expire the new account.
        val epoch = auth.epoch
        val account = if (signed) auth.current else null
        return try {
            sendRemix(endpoint, extra, remixVersion, account, epoch)
        } catch (e: BadRequest) {
            if (remixVersion == YtmClients.WEB_REMIX_FALLBACK_VERSION) throw malformed()
            val text = try {
                sendRemix(endpoint, extra, YtmClients.WEB_REMIX_FALLBACK_VERSION, account, epoch)
            } catch (_: BadRequest) {
                throw malformed()
            }
            if (!extra.has("continuation")) remixVersion = YtmClients.WEB_REMIX_FALLBACK_VERSION
            text
        }
    }

    /** HTTP 400; not an [IOException] so it is not mistaken for a network failure. */
    private class BadRequest : RuntimeException()

    private fun sendRemix(
        endpoint: String,
        extra: JSONObject,
        version: String,
        account: YtmAuthStore.Account?,
        epoch: Int,
    ): String {
        val vid = visitorId()
        val client = JSONObject()
            .put("clientName", "WEB_REMIX")
            .put("clientVersion", version)
            .put("hl", "en")
            .put("gl", "US")
        vid?.let { client.put("visitorData", it) }
        val body = JSONObject(extra.toString()).put("context", JSONObject().put("client", client))

        val req = Request.Builder()
            .url("${YtmHttp.MUSIC_ORIGIN}/youtubei/v1/${endpoint.trimStart('/')}?prettyPrint=false")
            .post(body.toString().toRequestBody(JSON))
            .header("User-Agent", YtmHttp.WEB_USER_AGENT)
            .header("Origin", YtmHttp.MUSIC_ORIGIN)
            .header("Referer", "${YtmHttp.MUSIC_ORIGIN}/")
            .header("Accept-Language", "en-US,en;q=0.9")
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", version)
            .apply { vid?.let { header("X-Goog-Visitor-Id", it) } }
            .apply { if (account != null) signed(this, account) }
            .build()

        return call(req) { resp ->
            when (resp.code) {
                200 -> {}
                400 -> throw BadRequest()
                401 -> throw authExpired(if (account != null) epoch else null)
                403 -> {
                    val err = readCapped(resp, MAX_ERROR_BYTES)
                    if (account != null && ytmIsAuthExpired(err)) throw authExpired(epoch)
                    throw YtmException(YtmException.Kind.NotFound, "Not found or private")
                }
                404 -> throw YtmException(YtmException.Kind.NotFound, "Not found or private")
                429 -> throw rateLimited()
                else -> throw offline()
            }
            val text = readCapped(resp, YtmHttp.MAX_JSON_BYTES)
            ytmVisitorId(text, resp.header("X-Goog-Visitor-Id"))?.let { visitor = it to epoch }
            text
        }
    }

    private fun signed(b: Request.Builder, a: YtmAuthStore.Account) {
        b.header("Cookie", a.cookieHeader)
            .header("Authorization", ytmAuthorization(a.sapisid, (System.currentTimeMillis() / 1000).toULong()))
            .header("X-Origin", YtmHttp.MUSIC_ORIGIN)
            .header("X-Goog-AuthUser", "0")
    }

    /** [epoch] is the sign-in generation the request was signed under; null for unsigned requests. */
    private fun authExpired(epoch: Int?): YtmException {
        if (epoch != null) auth.markExpired(epoch)
        return YtmException(YtmException.Kind.AuthExpired, "YouTube Music sign-in expired. Sign in again in Settings.")
    }

    @WorkerThread
    fun browse(browseId: String, signed: Boolean = true): String =
        postRemix("browse", JSONObject().put("browseId", browseId), signed)

    @WorkerThread
    fun continuation(endpoint: String, token: String): String =
        postRemix(endpoint, JSONObject().put("continuation", token))

    @WorkerThread
    fun search(query: String, params: String): String =
        postRemix("search", JSONObject().put("query", query).put("params", params))

    /** Up-next / radio for a track (`RDAMVM<id>` radio unless a playlist is given) and its lyrics id. */
    @WorkerThread
    fun next(videoId: String, playlistId: String?, audioOnly: Boolean = true): String = postRemix(
        "next",
        JSONObject()
            .put("videoId", videoId)
            .put("playlistId", playlistId?.takeIf { it.isNotBlank() } ?: "RDAMVM$videoId")
            .put("isAudioOnly", audioOnly),
    )

    // -- ANDROID_MUSIC (timed lyrics) ------------------------------------------------------------

    /** The lyrics tab via the Android app client, which carries timed lines. No cookies. */
    @WorkerThread
    fun timedLyrics(lyricsBrowseId: String): String {
        val c = YtmClients.ANDROID_MUSIC
        val client = JSONObject().put("clientName", c.name).put("clientVersion", c.version).put("hl", "en")
        c.extraContext.forEach { (k, v) -> client.put(k, v) }
        val body = JSONObject().put("browseId", lyricsBrowseId).put("context", JSONObject().put("client", client))
        val req = Request.Builder()
            .url("${YtmHttp.MUSIC_ORIGIN}/youtubei/v1/browse?prettyPrint=false")
            .post(body.toString().toRequestBody(JSON))
            .header("User-Agent", c.userAgent)
            .build()
        call(req) { resp ->
            if (resp.code != 200) throw offline()
            return readCapped(resp, MAX_LYRICS_BYTES)
        }
    }

    // -- /player -----------------------------------------------------------------------------------

    /** The anonymous VISIONOS `/player` answer: plain stream URLs, no JS player needed. */
    @WorkerThread
    fun visionosPlayer(videoId: String): String {
        val c = YtmClients.VISIONOS
        val visitor = anonymousVisitorId()
        val client = JSONObject()
            .put("clientName", c.name)
            .put("clientVersion", c.version)
            .put("hl", "en")
            .put("gl", "US")
        c.extraContext.forEach { (k, v) -> client.put(k, v) }
        visitor?.let { client.put("visitorData", it) }
        val body = JSONObject()
            .put("videoId", videoId)
            .put("context", JSONObject().put("client", client))
            .put("contentCheckOk", true)
            .put("racyCheckOk", true)
        val req = Request.Builder()
            .url("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .post(body.toString().toRequestBody(JSON))
            .header("User-Agent", c.userAgent)
            .header("X-YouTube-Client-Name", c.id)
            .header("X-YouTube-Client-Version", c.version)
            .apply { visitor?.let { header("X-Goog-Visitor-Id", it) } }
            .build()
        return playerCall(req)
    }

    /**
     * The signed-in WEB_REMIX `/player` answer. Its URLs are signature-ciphered for the `base.js`
     * whose [signatureTimestamp] is sent; a Premium account gets its 256 kbps Opus here.
     */
    @WorkerThread
    fun webRemixPlayer(videoId: String, signatureTimestamp: Long): String {
        val epoch = auth.epoch
        val account = auth.current ?: throw authExpired(null)
        val version = remixVersion
        val vid = visitorId()
        val client = JSONObject()
            .put("clientName", "WEB_REMIX")
            .put("clientVersion", version)
            .put("hl", "en")
            .put("gl", "US")
        vid?.let { client.put("visitorData", it) }
        val body = JSONObject()
            .put("videoId", videoId)
            .put(
                "context",
                JSONObject().put("client", client).put("user", JSONObject().put("lockedSafetyMode", false)),
            )
            .put("contentCheckOk", true)
            .put("racyCheckOk", true)
            .put(
                "playbackContext",
                JSONObject().put("contentPlaybackContext", JSONObject().put("signatureTimestamp", signatureTimestamp)),
            )
        val req = Request.Builder()
            .url("${YtmHttp.MUSIC_ORIGIN}/youtubei/v1/player?prettyPrint=false")
            .post(body.toString().toRequestBody(JSON))
            .header("User-Agent", YtmHttp.WEB_USER_AGENT)
            .header("X-Goog-Api-Format-Version", "1")
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", version)
            .header("Referer", "${YtmHttp.MUSIC_ORIGIN}/")
            .apply { vid?.let { header("X-Goog-Visitor-Id", it) } }
            .apply { signed(this, account) }
            .build()
        return playerCall(req, signedEpoch = epoch)
    }

    /** [signedEpoch] is the sign-in epoch a signed request was built under; null when anonymous. */
    private fun playerCall(req: Request, signedEpoch: Int? = null): String = call(req) { resp ->
        when (resp.code) {
            200 -> readCapped(resp, YtmHttp.MAX_JSON_BYTES)
            401 -> throw authExpired(signedEpoch)
            403 -> {
                val err = readCapped(resp, MAX_ERROR_BYTES)
                if (signedEpoch != null && ytmIsAuthExpired(err)) throw authExpired(signedEpoch)
                throw YtmException(YtmException.Kind.Unplayable, "YouTube refused the request")
            }
            429 -> throw rateLimited()
            else -> throw offline()
        }
    }

    /** Visitor id for anonymous requests (VISIONOS), fetched once per 30 minutes. */
    private fun anonymousVisitorId(): String? {
        anonVisitor?.let { (id, at) -> if (SystemClock.elapsedRealtime() - at < VISITOR_TTL_MS) return id }
        val client = JSONObject()
            .put("clientName", "WEB_REMIX")
            .put("clientVersion", remixVersion)
            .put("hl", "en")
            .put("gl", "US")
        val req = Request.Builder()
            .url("${YtmHttp.MUSIC_ORIGIN}/youtubei/v1/visitor_id?prettyPrint=false")
            .post(JSONObject().put("context", JSONObject().put("client", client)).toString().toRequestBody(JSON))
            .header("User-Agent", YtmHttp.WEB_USER_AGENT)
            .header("Origin", YtmHttp.MUSIC_ORIGIN)
            .build()
        return runCatching {
            call(req) { resp ->
                if (resp.code != 200) return null
                ytmVisitorId(readCapped(resp, YtmHttp.MAX_JSON_BYTES), resp.header("X-Goog-Visitor-Id"))
            }
        }.getOrNull()?.also { anonVisitor = it to SystemClock.elapsedRealtime() }
    }

    // -- JS player (for deciphering) ---------------------------------------------------------------

    /** A watch page, which names the current `base.js` (`jsUrl`). */
    @WorkerThread
    fun watchPage(videoId: String): String {
        val req = Request.Builder()
            .url("https://www.youtube.com/watch?v=$videoId&bpctr=9999999999")
            .header("User-Agent", YtmHttp.WEB_USER_AGENT)
            // Skips the EU consent interstitial, which carries no ytcfg.
            .header("Cookie", "SOCS=CAI")
            .build()
        call(req) { resp ->
            if (resp.code != 200) throw offline()
            return readCapped(resp, MAX_PAGE_BYTES)
        }
    }

    @WorkerThread
    fun playerJs(url: String): String {
        if (!url.startsWith("https://www.youtube.com/s/player/")) throw malformed()
        val req = Request.Builder().url(url).header("User-Agent", YtmHttp.WEB_USER_AGENT).build()
        call(req) { resp ->
            if (resp.code != 200) throw offline()
            return readCapped(resp, MAX_PAGE_BYTES)
        }
    }

    // -- plumbing ---------------------------------------------------------------------------------

    /**
     * Runs [req] and [block] on its response. The body is read inside [block], so socket timeouts
     * while reading are caught here too: every [IOException] becomes an Offline [YtmException]
     * (messages never include URLs or headers, which may carry credentials).
     */
    private inline fun <T> call(req: Request, block: (Response) -> T): T = try {
        YtmHttp.client.newCall(req).execute().use(block)
    } catch (e: YtmException) {
        throw e
    } catch (e: IOException) {
        throw YtmException(YtmException.Kind.Offline, "YouTube Music is unreachable").apply { initCause(e) }
    }

    private fun offline() = YtmException(YtmException.Kind.Offline, "YouTube Music is unreachable")

    private fun rateLimited() =
        YtmException(YtmException.Kind.RateLimited, "YouTube Music is rate limiting requests; try again shortly")

    private fun malformed() = YtmException(YtmException.Kind.Malformed, "Unexpected answer from YouTube Music")

    companion object {
        private val JSON = "application/json".toMediaType()
        private const val MAX_ERROR_BYTES = 64L * 1024
        private const val MAX_LYRICS_BYTES = 4L * 1024 * 1024
        private const val MAX_PAGE_BYTES = 8L * 1024 * 1024
        private const val VISITOR_TTL_MS = 30L * 60 * 1000

        /** The body as text, refusing anything over [max] bytes. */
        internal fun readCapped(resp: Response, max: Long): String {
            val source = resp.body.source()
            val buf = Buffer()
            while (buf.size <= max) {
                if (source.read(buf, 64 * 1024) == -1L) return buf.readUtf8()
            }
            throw YtmException(YtmException.Kind.Malformed, "Answer from YouTube Music is too large")
        }
    }
}
