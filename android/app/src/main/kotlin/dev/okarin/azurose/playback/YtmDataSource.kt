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
import dev.okarin.azurose.online.ytm.Ytm
import dev.okarin.azurose.online.ytm.YtmException
import dev.okarin.azurose.online.ytm.YtmHttp
import dev.okarin.azurose.online.ytm.YtmStream
import java.io.IOException

/**
 * The HTTP data source for the player. `https://…` passes straight to OkHttp; `ytm://<videoId>`
 * (audio) and `ytm-video://<videoId>?h=<maxHeight>` (picture-only music video) are resolved to a
 * googlevideo URL and fetched in [CHUNK]-sized range requests (open-ended requests get throttled).
 *
 * A chunk refused with 403/410 (URL expired or revoked) is resolved again once and the read resumes
 * at the same byte, so a long pause or a network change does not end the track.
 */
@UnstableApi
class YtmDataSource private constructor(
    private val http: OkHttpDataSource,
    private val quality: () -> String,
) : BaseDataSource(true) {

    class Factory(private val quality: () -> String) : DataSource.Factory {
        private val http = OkHttpDataSource.Factory(YtmHttp.streamClient)

        override fun createDataSource(): DataSource = YtmDataSource(http.createDataSource() as OkHttpDataSource, quality)
    }

    private var passthrough = false
    private var spec: DataSpec? = null
    private var stream: YtmStream? = null
    private var video = false
    private var videoHeight = 0

    /** Quality read once in [open]: a setting change mid-track must not switch files on a re-resolve. */
    private var openQuality = "normal"

    /** Absolute read position in the resource. */
    private var position = 0L

    /** Absolute end (exclusive), or [C.LENGTH_UNSET] when not yet known. */
    private var end = C.LENGTH_UNSET.toLong()
    private var chunkOpen = false
    private var chunkRemaining = 0L
    private var opened = false

    override fun open(dataSpec: DataSpec): Long {
        val scheme = dataSpec.uri.scheme
        if (scheme != SCHEME_AUDIO && scheme != SCHEME_VIDEO) {
            passthrough = true
            // `addTransferListener` is final in BaseDataSource, so the inner source (which has no
            // listeners) is wrapped: transfers are reported from here instead.
            transferInitializing(dataSpec)
            val length = http.open(dataSpec)
            opened = true
            transferStarted(dataSpec)
            return length
        }
        passthrough = false
        spec = dataSpec
        transferInitializing(dataSpec)
        video = scheme == SCHEME_VIDEO
        openQuality = quality()
        videoHeight = dataSpec.uri.getQueryParameter("h")?.toIntOrNull() ?: 1080
        // Parsed by hand: `Uri.host` may case-fold, and video ids are case-sensitive.
        val videoId = dataSpec.uri.toString().substringAfter("://").substringBefore('?').substringBefore('/')
        if (videoId.isEmpty()) throw badSource("Missing YouTube video id")
        stream = resolve(videoId, refresh = false)
        position = dataSpec.position
        val total = stream?.contentLength
        end = when {
            dataSpec.length != C.LENGTH_UNSET.toLong() -> dataSpec.position + dataSpec.length
            total != null -> total
            else -> C.LENGTH_UNSET.toLong()
        }
        openChunk()
        opened = true
        transferStarted(dataSpec)
        return if (end == C.LENGTH_UNSET.toLong()) C.LENGTH_UNSET.toLong() else end - dataSpec.position
    }

    override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
        if (passthrough) {
            val n = http.read(buffer, offset, length)
            if (n > 0) bytesTransferred(n)
            return n
        }
        if (length == 0) return 0
        if (end != C.LENGTH_UNSET.toLong() && position >= end) return C.RESULT_END_OF_INPUT
        var empty = 0
        while (true) {
            if (!chunkOpen || chunkRemaining == 0L) {
                closeChunk()
                if (end != C.LENGTH_UNSET.toLong() && position >= end) return C.RESULT_END_OF_INPUT
                openChunk()
            }
            val want = if (chunkRemaining == C.LENGTH_UNSET.toLong()) length else minOf(length.toLong(), chunkRemaining).toInt()
            val n = try {
                http.read(buffer, offset, want)
            } catch (e: HttpDataSource.HttpDataSourceException) {
                // A dropped connection mid-chunk: reopen from the current byte once.
                closeChunk()
                openChunk()
                http.read(buffer, offset, want)
            }
            if (n == C.RESULT_END_OF_INPUT) {
                closeChunk()
                // The server sent less than the chunk: the resource ends here.
                if (end == C.LENGTH_UNSET.toLong() || position >= end) return C.RESULT_END_OF_INPUT
                // Bytes are still owed; a server that keeps answering with empty bodies must not loop forever.
                if (++empty > MAX_EMPTY_CHUNKS) throw badSource("Stream returned empty chunks before its end")
                continue
            }
            position += n
            if (chunkRemaining != C.LENGTH_UNSET.toLong()) chunkRemaining -= n
            bytesTransferred(n)
            return n
        }
    }

    private fun openChunk() {
        val s = stream ?: throw badSource("No stream")
        val chunkEnd = if (end == C.LENGTH_UNSET.toLong()) position + CHUNK else minOf(position + CHUNK, end)
        val length = chunkEnd - position
        try {
            openRange(s, length)
        } catch (e: HttpDataSource.InvalidResponseCodeException) {
            if (e.responseCode != 403 && e.responseCode != 410) throw e
            // Expired or revoked URL: resolve again and resume at the same byte.
            Ytm.resolver.invalidate(s.videoId)
            val fresh = resolve(s.videoId, refresh = true)
            // Resuming at `position` is only valid inside the same file.
            val sameLength = s.contentLength == null || fresh.contentLength == null || s.contentLength == fresh.contentLength
            if (fresh.itag != s.itag || !sameLength) {
                throw YtmSourceException(YtmException(YtmException.Kind.Unplayable, "The stream changed while playing; skipping"))
            }
            stream = fresh
            openRange(fresh, length)
        }
        chunkOpen = true
        if (end == C.LENGTH_UNSET.toLong()) {
            totalFromContentRange()?.let { end = it }
        }
        chunkRemaining = if (end == C.LENGTH_UNSET.toLong()) C.LENGTH_UNSET.toLong() else minOf(length, end - position)
    }

    private fun openRange(s: YtmStream, length: Long) {
        val headers = buildMap {
            put("User-Agent", s.userAgent)
            if (s.userAgent == YtmHttp.WEB_USER_AGENT) {
                put("Origin", YtmHttp.MUSIC_ORIGIN)
                put("Referer", "${YtmHttp.MUSIC_ORIGIN}/")
            }
        }
        val chunk = DataSpec.Builder()
            .setUri(Uri.parse(s.url))
            .setPosition(position)
            .setLength(length)
            .setHttpRequestHeaders(headers)
            .build()
        http.open(chunk)
    }

    /** Total size from `Content-Range: bytes a-b/total`, when the first chunk tells it. */
    private fun totalFromContentRange(): Long? = http.responseHeaders.entries
        .firstOrNull { it.key.equals("Content-Range", ignoreCase = true) }
        ?.value?.firstOrNull()
        ?.substringAfterLast('/')
        ?.toLongOrNull()

    private fun closeChunk() {
        if (chunkOpen) {
            chunkOpen = false
            runCatching { http.close() }
        }
    }

    private fun resolve(videoId: String, refresh: Boolean): YtmStream = try {
        if (refresh) Ytm.resolver.invalidate(videoId)
        if (video) Ytm.resolver.resolveVideo(videoId, videoHeight) else Ytm.resolver.resolve(videoId, openQuality)
    } catch (e: YtmException) {
        throw YtmSourceException(e)
    }

    override fun getUri(): Uri? = if (passthrough) http.uri else spec?.uri

    override fun getResponseHeaders(): Map<String, List<String>> =
        if (passthrough) http.responseHeaders else emptyMap()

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
        closeChunk()
        spec = null
        stream = null
        if (opened) {
            opened = false
            transferEnded()
        }
    }

    private fun badSource(msg: String) =
        DataSourceException(msg, null, PlaybackException.ERROR_CODE_IO_UNSPECIFIED)

    companion object {
        const val SCHEME_AUDIO = "ytm"
        const val SCHEME_VIDEO = "ytm-video"

        /** 1 MiB: about a minute of 128 kbps audio per request. */
        private const val CHUNK = 1L shl 20

        /** Empty chunk answers tolerated in a row before the read fails. */
        private const val MAX_EMPTY_CHUNKS = 3

        fun videoUri(videoId: String, maxHeight: Int): Uri = Uri.parse("$SCHEME_VIDEO://$videoId?h=$maxHeight")
    }
}

/**
 * A stream that could not be resolved; [cause] carries the user-facing reason. The playback layer
 * reports [YtmException.message] and skips the item.
 */
class YtmSourceException(override val cause: YtmException) :
    IOException(cause.message, cause)
