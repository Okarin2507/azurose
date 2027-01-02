package dev.okarin.azurose.playback

import android.net.Uri
import androidx.media3.common.C
import androidx.media3.common.PlaybackException
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.BaseDataSource
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSourceException
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.HttpDataSource
import androidx.media3.datasource.okhttp.OkHttpDataSource
import okhttp3.ConnectionPool
import okhttp3.OkHttpClient
import java.io.IOException
import java.io.InterruptedIOException
import java.net.SocketTimeoutException
import java.util.concurrent.TimeUnit

/**
 * HTTP [DataSource] that handles `googlevideo.com` media streams the way YouTube expects:
 *
 * - Sends the client-matching browser `User-Agent` (and `Origin` / `Referer` for `WEB_REMIX`
 *   streams) instead of Media3's default `AndroidXMedia3/...` agent, which `googlevideo.com`
 *   rejects with HTTP 403.
 * - Fetches in bounded [CHUNK_BYTES] `Range` requests so YouTube does not throttle open-ended
 *   requests, matching both desktop libmpv and the legacy Android `YtmDataSource`.
 * - Reopens the current chunk once on mid-chunk transport drops (without retrying when the
 *   loader thread was interrupted).
 *
 * Non-`googlevideo.com` HTTP(S) URLs (and non-GET requests) pass through to the underlying
 * [HttpDataSource].
 */
@UnstableApi
class GooglevideoDataSource private constructor(
    private val http: HttpDataSource,
    private val preloadCoordinator: GooglevideoPreloadCoordinator? = null,
) : BaseDataSource(true) {

    class Factory internal constructor(
        private val preloadCoordinator: GooglevideoPreloadCoordinator?,
    ) : DataSource.Factory {
        constructor() : this(null)

        // Leave `userAgent` unset (null) on `OkHttpDataSource.Factory`: Media3 applies
        // `this.userAgent` *after* `DataSpec.httpRequestHeaders`, so setting a factory UA would
        // silently overwrite per-request `WEB_USER_AGENT` / `VISIONOS_USER_AGENT` headers.
        // Shared OkHttpClient enables HTTP/2 multiplexing and TLS session resumption across
        // chunked range requests, adaptive video+audio pairs, and consecutive tracks while
        // `followSslRedirects(false)` prevents HTTPS -> HTTP downgrades.
        private val httpFactory = newHttpDataSourceFactory()

        internal fun createHttpDataSource(): HttpDataSource = httpFactory.createDataSource()

        override fun createDataSource(): DataSource =
            GooglevideoDataSource(createHttpDataSource(), preloadCoordinator)
    }

    private val chunkStream = GooglevideoChunkStream(Media3RangeTransport(http))
    private var cachedReader: CachedGooglevideoReader? = null
    private var passthrough = false
    private var currentUri: Uri? = null
    private var opened = false

    override fun open(dataSpec: DataSpec): Long {
        val url = dataSpec.uri.toString()
        val isGooglevideo = isGooglevideoHttpsUrl(url)
        if (!isGooglevideo || dataSpec.httpMethod != DataSpec.HTTP_METHOD_GET) {
            val effectiveSpec = if (isGooglevideo) {
                dataSpec.buildUpon()
                    .setHttpRequestHeaders(mergeGooglevideoHeaders(url, dataSpec.httpRequestHeaders))
                    .build()
            } else {
                withDefaultUserAgentIfAbsent(dataSpec)
            }
            passthrough = true
            transferInitializing(effectiveSpec)
            val length = try {
                http.open(effectiveSpec)
            } catch (e: IOException) {
                passthrough = false
                throw e
            }
            opened = true
            transferStarted(effectiveSpec)
            return length
        }
        passthrough = false
        currentUri = dataSpec.uri
        transferInitializing(dataSpec)
        val flags = dataSpec.flags and DataSpec.FLAG_ALLOW_GZIP.inv()
        val reader = preloadCoordinator?.acquireReader(url)
        val length = try {
            if (reader != null) {
                cachedReader = reader
                reader.open(
                    position = dataSpec.position,
                    length = dataSpec.length,
                    callerHeaders = dataSpec.httpRequestHeaders,
                    flags = flags,
                )
            } else {
                chunkStream.open(
                    url = url,
                    position = dataSpec.position,
                    length = dataSpec.length,
                    callerHeaders = dataSpec.httpRequestHeaders,
                    flags = flags,
                )
            }
        } catch (e: IOException) {
            cachedReader?.close()
            cachedReader = null
            currentUri = null
            throw e
        }
        opened = true
        transferStarted(dataSpec)
        return length
    }

    override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
        if (passthrough) {
            val n = http.read(buffer, offset, length)
            if (n > 0) bytesTransferred(n)
            return n
        }
        val n = cachedReader?.read(buffer, offset, length) ?: chunkStream.read(buffer, offset, length)
        if (n > 0) bytesTransferred(n)
        return n
    }

    override fun getUri(): Uri? = if (passthrough) http.uri else currentUri

    override fun getResponseHeaders(): Map<String, List<String>> = when {
        passthrough -> http.responseHeaders
        cachedReader != null -> cachedReader!!.responseHeaders
        else -> chunkStream.responseHeaders
    }

    override fun close() {
        if (passthrough) {
            passthrough = false
            try {
                http.close()
            } finally {
                if (opened) {
                    opened = false
                    transferEnded()
                }
            }
            return
        }
        try {
            val reader = cachedReader
            cachedReader = null
            if (reader != null) {
                reader.close()
            } else {
                chunkStream.close()
            }
        } finally {
            currentUri = null
            if (opened) {
                opened = false
                transferEnded()
            }
        }
    }

    private fun withDefaultUserAgentIfAbsent(dataSpec: DataSpec): DataSpec {
        val hasUa = dataSpec.httpRequestHeaders.keys.any { it.equals("User-Agent", ignoreCase = true) }
        return if (hasUa) {
            dataSpec
        } else {
            dataSpec.withAdditionalHeaders(mapOf("User-Agent" to DEFAULT_YTM_USER_AGENT))
        }
    }

    private class Media3RangeTransport(
        private val http: HttpDataSource,
    ) : GooglevideoRangeTransport {
        override fun open(
            url: String,
            position: Long,
            length: Long,
            headers: Map<String, String>,
            flags: Int,
        ): OpenedRange {
            val spec = DataSpec.Builder()
                .setUri(Uri.parse(url))
                .setPosition(position)
                .setLength(length)
                .setHttpRequestHeaders(headers)
                .setFlags(flags)
                .build()
            val openedLength = http.open(spec)
            val resolved = http.uri?.toString()?.takeIf(::isGooglevideoHttpsUrl)
            return OpenedRange(
                responseCode = http.responseCode,
                contentLength = openedLength,
                responseHeaders = http.responseHeaders,
                resolvedUrl = resolved,
            )
        }

        override fun read(buffer: ByteArray, offset: Int, length: Int): Int =
            http.read(buffer, offset, length)

        override fun close() {
            http.close()
        }

        override fun isRetryableReadError(error: IOException): Boolean =
            isRetryableGooglevideoError(error)

        override fun isOutOfRangeError(error: IOException): Boolean {
            if (error is HttpDataSource.InvalidResponseCodeException && error.responseCode == 416) {
                return true
            }
            return error is DataSourceException &&
                error.reason == PlaybackException.ERROR_CODE_IO_READ_POSITION_OUT_OF_RANGE
        }
    }

    companion object {
        /** 4 MiB per HTTP Range request: covers most tracks in 1-2 requests while avoiding open-ended throttling. */
        internal const val CHUNK_BYTES: Long = 4L shl 20

        /** Empty chunk answers tolerated in a row before failing the read. */
        internal const val MAX_EMPTY_CHUNKS: Int = 3

        private const val CONNECT_TIMEOUT_MS = 8_000
        private const val READ_TIMEOUT_MS = 15_000
        private const val MAX_IDLE_CONNECTIONS = 8
        private const val KEEP_ALIVE_MINUTES = 5L

        private val sharedHttpClient: OkHttpClient by lazy {
            OkHttpClient.Builder()
                .connectTimeout(CONNECT_TIMEOUT_MS.toLong(), TimeUnit.MILLISECONDS)
                .readTimeout(READ_TIMEOUT_MS.toLong(), TimeUnit.MILLISECONDS)
                .followRedirects(true)
                .followSslRedirects(false)
                .addNetworkInterceptor { chain ->
                    val request = chain.request()
                    val response = chain.proceed(request)
                    if (response.isRedirect && isGooglevideoHttpsUrl(request.url.toString())) {
                        val location = response.header("Location")
                        val target = location?.let { request.url.resolve(it)?.toString() }
                        if (target == null || !isGooglevideoHttpsUrl(target)) {
                            response.close()
                            throw IOException("Blocked redirect from googlevideo.com to disallowed host")
                        }
                    }
                    response
                }
                .connectionPool(ConnectionPool(MAX_IDLE_CONNECTIONS, KEEP_ALIVE_MINUTES, TimeUnit.MINUTES))
                .build()
        }

        private fun newHttpDataSourceFactory(): OkHttpDataSource.Factory =
            OkHttpDataSource.Factory(sharedHttpClient)

        internal fun createDefaultRangeTransport(): GooglevideoRangeTransport =
            Media3RangeTransport(newHttpDataSourceFactory().createDataSource())

        /** Must match `STREAM_PROBE_USER_AGENT` / `FIXED_YTM_USER_AGENT` in Rust. */
        internal const val DEFAULT_YTM_USER_AGENT =
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"

        /** Must match `WEB_USER_AGENT` in `crates/azurose-online/src/ytm/stream.rs`. */
        internal const val WEB_USER_AGENT =
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0"

        /** Must match `VISIONOS_UA` in `crates/azurose-online/src/ytm/stream.rs`. */
        internal const val VISIONOS_USER_AGENT =
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15"

        internal const val MUSIC_ORIGIN = "https://music.youtube.com"
        internal const val MUSIC_REFERER = "https://music.youtube.com/"
    }
}

/**
 * Classifies whether a `googlevideo.com` range transport error is transient and safe to retry.
 *
 * - Thread interrupts and non-timeout [InterruptedIOException]s (loader cancellation) are never retried.
 * - [SocketTimeoutException] (which extends [InterruptedIOException] in Java) IS retryable.
 * - [HttpDataSource.InvalidResponseCodeException] is only retryable for 429 and 5xx responses,
 *   never for permanent 4xx rejections (403, 404, 410, 416).
 */
@UnstableApi
internal fun isRetryableGooglevideoError(
    error: IOException,
    threadInterrupted: Boolean = Thread.currentThread().isInterrupted,
): Boolean {
    if (threadInterrupted) return false
    if (isCancellationInterrupt(error) || isCancellationInterrupt(error.cause)) return false
    if (error is HttpDataSource.InvalidResponseCodeException) {
        return error.responseCode == 429 || error.responseCode in 500..599
    }
    return error is HttpDataSource.HttpDataSourceException
}

private fun isCancellationInterrupt(t: Throwable?): Boolean =
    t is InterruptedIOException && t !is SocketTimeoutException

internal data class OpenedRange(
    val responseCode: Int,
    val contentLength: Long,
    val responseHeaders: Map<String, List<String>>,
    val resolvedUrl: String? = null,
)

/**
 * Pure JVM transport abstraction behind [GooglevideoChunkStream] so the chunked range state
 * machine can be unit-tested without Android framework stubs.
 */
internal interface GooglevideoRangeTransport {
    @Throws(IOException::class)
    fun open(
        url: String,
        position: Long,
        length: Long,
        headers: Map<String, String>,
        flags: Int,
    ): OpenedRange

    @Throws(IOException::class)
    fun read(buffer: ByteArray, offset: Int, length: Int): Int

    @Throws(IOException::class)
    fun close()

    fun isRetryableReadError(error: IOException): Boolean

    fun isOutOfRangeError(error: IOException): Boolean
}

/**
 * Pure chunked HTTP range reader for `googlevideo.com` URLs.
 */
@UnstableApi
internal class GooglevideoChunkStream(
    private val transport: GooglevideoRangeTransport,
    private val chunkBytes: Long = GooglevideoDataSource.CHUNK_BYTES,
) {
    private var url: String? = null
    private var requestHeaders: Map<String, String> = emptyMap()
    private var requestFlags: Int = 0
    private var startPosition: Long = 0L
    private var position: Long = 0L
    private var end: Long = C.LENGTH_UNSET.toLong()
    private var chunkOpen: Boolean = false
    private var chunkRemaining: Long = 0L

    var responseHeaders: Map<String, List<String>> = emptyMap()
        private set

    @Throws(IOException::class)
    fun open(
        url: String,
        position: Long,
        length: Long,
        callerHeaders: Map<String, String> = emptyMap(),
        flags: Int = 0,
    ): Long {
        if (position < 0L) {
            throw DataSourceException(PlaybackException.ERROR_CODE_IO_READ_POSITION_OUT_OF_RANGE)
        }
        if (length != C.LENGTH_UNSET.toLong() && length < 0L) {
            throw DataSourceException(PlaybackException.ERROR_CODE_IO_UNSPECIFIED)
        }
        close()
        this.url = url
        this.requestHeaders = mergeGooglevideoHeaders(url, callerHeaders)
        this.requestFlags = flags
        this.startPosition = position
        this.position = position
        this.end = if (length == C.LENGTH_UNSET.toLong()) {
            C.LENGTH_UNSET.toLong()
        } else {
            addSaturating(position, length)
        }
        if (length == 0L) {
            return 0L
        }
        try {
            openChunk()
        } catch (e: IOException) {
            close()
            throw e
        }
        return if (end == C.LENGTH_UNSET.toLong()) {
            C.LENGTH_UNSET.toLong()
        } else {
            (end - position).coerceAtLeast(0L)
        }
    }

    @Throws(IOException::class)
    fun read(buffer: ByteArray, offset: Int, length: Int): Int {
        if (length == 0) return 0
        if (end != C.LENGTH_UNSET.toLong() && position >= end) return C.RESULT_END_OF_INPUT
        var emptyChunks = 0
        while (true) {
            if (!chunkOpen || chunkRemaining == 0L) {
                closeChunk()
                if (end != C.LENGTH_UNSET.toLong() && position >= end) {
                    return C.RESULT_END_OF_INPUT
                }
                if (!openNextChunkOrEof()) {
                    return C.RESULT_END_OF_INPUT
                }
            }
            val want = if (chunkRemaining == C.LENGTH_UNSET.toLong()) {
                length
            } else {
                minOf(length.toLong(), chunkRemaining).toInt()
            }
            val n = try {
                transport.read(buffer, offset, want)
            } catch (e: IOException) {
                if (!transport.isRetryableReadError(e)) throw e
                // Dropped connection mid-chunk: reopen from the current byte once.
                closeChunk()
                if (!openNextChunkOrEof()) {
                    return C.RESULT_END_OF_INPUT
                }
                val retryWant = if (chunkRemaining == C.LENGTH_UNSET.toLong()) {
                    length
                } else {
                    minOf(length.toLong(), chunkRemaining).toInt()
                }
                transport.read(buffer, offset, retryWant)
            }
            if (n == C.RESULT_END_OF_INPUT) {
                closeChunk()
                if (end == C.LENGTH_UNSET.toLong() || position >= end) {
                    return C.RESULT_END_OF_INPUT
                }
                if (++emptyChunks > GooglevideoDataSource.MAX_EMPTY_CHUNKS) {
                    throw DataSourceException(
                        "Stream returned empty chunks before its end",
                        null,
                        PlaybackException.ERROR_CODE_IO_UNSPECIFIED,
                    )
                }
                continue
            }
            if (n == 0) return 0
            position += n
            if (chunkRemaining != C.LENGTH_UNSET.toLong()) {
                chunkRemaining = (chunkRemaining - n).coerceAtLeast(0L)
                if (chunkRemaining == 0L) {
                    closeChunk()
                }
            }
            return n
        }
    }

    fun close() {
        closeChunk()
        url = null
        requestHeaders = emptyMap()
        requestFlags = 0
        responseHeaders = emptyMap()
        startPosition = 0L
        position = 0L
        end = C.LENGTH_UNSET.toLong()
        chunkRemaining = 0L
    }

    /**
     * Opens the next chunk at [position]; returns `false` when the stream has reached EOF
     * (either via a 416 on an unknown-length stream after reading past [startPosition], or via
     * `DefaultHttpDataSource`'s non-throwing 416 when `position == documentSize`).
     */
    @Throws(IOException::class)
    private fun openNextChunkOrEof(): Boolean {
        try {
            openChunk()
        } catch (e: IOException) {
            if (
                end == C.LENGTH_UNSET.toLong() &&
                position > startPosition &&
                transport.isOutOfRangeError(e)
            ) {
                end = position
                return false
            }
            throw e
        }
        return !(end != C.LENGTH_UNSET.toLong() && position >= end)
    }

    @Throws(IOException::class)
    private fun openChunk() {
        val targetUrl = url ?: throw DataSourceException(
            "No stream URL",
            null,
            PlaybackException.ERROR_CODE_IO_UNSPECIFIED,
        )
        val requestedLength = if (end == C.LENGTH_UNSET.toLong()) {
            chunkBytes
        } else {
            minOf(chunkBytes, (end - position).coerceAtLeast(0L))
        }
        var effectiveRequestedLength = requestedLength
        var opened = transport.open(
            url = targetUrl,
            position = position,
            length = requestedLength,
            headers = requestHeaders,
            flags = requestFlags,
        )
        chunkOpen = true
        responseHeaders = opened.responseHeaders
        opened.resolvedUrl?.let { resolved ->
            if (isGooglevideoHttpsUrl(resolved)) {
                url = resolved
            }
        }

        // `DefaultHttpDataSource` caps `bytesToRead` to `dataSpec.length` whenever a finite length
        // is passed, even on a `200 OK` full-body response. If the server ignored `Range` and more
        // than `requestedLength` may remain, reopen once with `C.LENGTH_UNSET` so the full body is
        // streamed without truncating at `CHUNK_BYTES`.
        var contentRangeTotal = parseContentRangeTotal(opened.responseHeaders)
        if (
            opened.responseCode == 200 &&
            contentRangeTotal == null &&
            (end == C.LENGTH_UNSET.toLong() || end - position > requestedLength)
        ) {
            closeChunk()
            effectiveRequestedLength = C.LENGTH_UNSET.toLong()
            opened = transport.open(
                url = targetUrl,
                position = position,
                length = C.LENGTH_UNSET.toLong(),
                headers = requestHeaders,
                flags = requestFlags,
            )
            chunkOpen = true
            responseHeaders = opened.responseHeaders
            contentRangeTotal = parseContentRangeTotal(opened.responseHeaders)
        }

        // Media3's `DefaultHttpDataSource.open` does not throw on `416` when
        // `Content-Range: bytes */<position>` matches `dataSpec.position`; it returns an empty
        // stream. Close immediately and mark EOF so we never enter empty-chunk retries.
        if (opened.responseCode == 416) {
            closeChunk()
            end = position
            chunkRemaining = 0L
            return
        }

        if (contentRangeTotal != null) {
            if (end == C.LENGTH_UNSET.toLong() || contentRangeTotal < end) {
                end = contentRangeTotal
            }
        } else if (
            opened.responseCode == 200 &&
            end == C.LENGTH_UNSET.toLong() &&
            opened.contentLength != C.LENGTH_UNSET.toLong()
        ) {
            end = addSaturating(position, opened.contentLength)
        }

        chunkRemaining = when {
            opened.contentLength != C.LENGTH_UNSET.toLong() -> {
                if (end != C.LENGTH_UNSET.toLong()) {
                    minOf(opened.contentLength, (end - position).coerceAtLeast(0L))
                } else {
                    opened.contentLength
                }
            }
            end != C.LENGTH_UNSET.toLong() -> {
                val remaining = (end - position).coerceAtLeast(0L)
                if (effectiveRequestedLength == C.LENGTH_UNSET.toLong()) {
                    remaining
                } else {
                    minOf(effectiveRequestedLength, remaining)
                }
            }
            else -> C.LENGTH_UNSET.toLong()
        }
    }

    private fun closeChunk() {
        if (chunkOpen) {
            chunkOpen = false
            chunkRemaining = 0L
            runCatching { transport.close() }
        }
    }
}

private fun addSaturating(a: Long, b: Long): Long =
    if (Long.MAX_VALUE - a < b) Long.MAX_VALUE else a + b

/**
 * Validates that [url] is an HTTPS `*.googlevideo.com` URL without userinfo or control chars,
 * matching `validate_googlevideo_https_url` in `crates/azurose-online/src/ytm/player.rs`.
 */
internal fun isGooglevideoHttpsUrl(url: String): Boolean {
    val trimmed = url.trim()
    if (!trimmed.startsWith("https://", ignoreCase = true)) return false
    if (!trimmed.all { it.code in 0x21..0x7E }) return false
    val afterScheme = trimmed.substring("https://".length)
    val authorityEnd = afterScheme.indexOfAny(charArrayOf('/', '?', '#')).let {
        if (it == -1) afterScheme.length else it
    }
    val authority = afterScheme.substring(0, authorityEnd)
    if (authority.isEmpty() || authority.any { it == '@' || it == '\\' || it == '%' }) return false
    val colon = authority.indexOf(':')
    val host: String
    if (colon >= 0) {
        host = authority.substring(0, colon)
        val port = authority.substring(colon + 1)
        if (port.isEmpty() || !port.all { it in '0'..'9' }) return false
    } else {
        host = authority
    }
    if (host.isEmpty()) return false
    val hostLower = host.lowercase()
    return hostLower == "googlevideo.com" || hostLower.endsWith(".googlevideo.com")
}

/**
 * Selects HTTP headers that match the Innertube client encoded in the `googlevideo.com` URL's
 * `c=` query parameter.
 */
internal fun headersForGooglevideoUrl(url: String): Map<String, String> =
    when (queryParameter(url, "c")?.uppercase()) {
        "WEB_REMIX", "WEB" -> mapOf(
            "User-Agent" to GooglevideoDataSource.WEB_USER_AGENT,
            "Origin" to GooglevideoDataSource.MUSIC_ORIGIN,
            "Referer" to GooglevideoDataSource.MUSIC_REFERER,
        )
        "VISIONOS" -> mapOf(
            "User-Agent" to GooglevideoDataSource.VISIONOS_USER_AGENT,
        )
        else -> mapOf(
            "User-Agent" to GooglevideoDataSource.DEFAULT_YTM_USER_AGENT,
        )
    }

internal fun mergeGooglevideoHeaders(
    url: String,
    callerHeaders: Map<String, String>,
): Map<String, String> {
    val merged = LinkedHashMap<String, String>(callerHeaders.size + 3)
    for ((key, value) in callerHeaders) {
        if (
            key.equals("User-Agent", ignoreCase = true) ||
            key.equals("Origin", ignoreCase = true) ||
            key.equals("Referer", ignoreCase = true) ||
            key.equals("Range", ignoreCase = true)
        ) {
            continue
        }
        merged[key] = value
    }
    merged.putAll(headersForGooglevideoUrl(url))
    return merged
}

/** Extracts the first raw value of query parameter [name] from [url] (pure JVM, no `Uri`). */
internal fun queryParameter(url: String, name: String): String? {
    val queryStart = url.indexOf('?')
    if (queryStart < 0) return null
    val fragmentStart = url.indexOf('#', startIndex = queryStart + 1)
    val query = if (fragmentStart >= 0) {
        url.substring(queryStart + 1, fragmentStart)
    } else {
        url.substring(queryStart + 1)
    }
    for (part in query.split('&')) {
        if (part.isEmpty()) continue
        val eq = part.indexOf('=')
        if (eq <= 0) continue
        if (part.substring(0, eq) == name) {
            return part.substring(eq + 1)
        }
    }
    return null
}

/**
 * Parses the total entity length from an HTTP `Content-Range: bytes <start>-<end>/<total>`
 * response header. Returns `null` when absent, unknown (`*`), or malformed.
 */
internal fun parseContentRangeTotal(responseHeaders: Map<String, List<String>>): Long? {
    val raw = responseHeaders.entries
        .firstOrNull { it.key.equals("Content-Range", ignoreCase = true) }
        ?.value
        ?.firstOrNull()
        ?.trim()
        ?: return null
    if (!raw.startsWith("bytes ", ignoreCase = true)) return null
    val spec = raw.substring("bytes ".length).trim()
    val slash = spec.indexOf('/')
    if (slash <= 0 || slash == spec.lastIndex) return null
    val rangePart = spec.substring(0, slash)
    val totalPart = spec.substring(slash + 1)
    val dash = rangePart.indexOf('-')
    if (dash <= 0 || dash == rangePart.lastIndex) return null
    val start = rangePart.substring(0, dash).toLongOrNull() ?: return null
    val endInclusive = rangePart.substring(dash + 1).toLongOrNull() ?: return null
    val total = totalPart.toLongOrNull() ?: return null
    if (start < 0L || endInclusive < start || total <= endInclusive) return null
    return total
}
