package dev.okarin.azurose.online.ytm

import androidx.annotation.WorkerThread
import uniffi.azurose_ffi.YtmCipherInfo
import uniffi.azurose_ffi.YtmPlayabilityInfo
import uniffi.azurose_ffi.YtmPlayerInfo
import uniffi.azurose_ffi.ytmAnalyzePlayer
import uniffi.azurose_ffi.ytmPickVideo
import uniffi.azurose_ffi.ytmStreamCacheUntil

/** A playable googlevideo URL. Never log [url]: it is bound to this device's IP for hours. */
class YtmStream(
    val videoId: String,
    val url: String,
    /** Format id of the chosen stream; a re-resolve must land on the same one to resume mid-file. */
    val itag: Int,
    val contentLength: Long?,
    val mime: String,
    val codec: String,
    val sampleRate: Int,
    val bitrateKbps: Int,
    /** Loudness relative to YouTube's target, dB (negative = louder than target). */
    val loudnessDb: Float?,
    val premium: Boolean,
    /** User agent the URL was issued to; googlevideo checks it against the `c=` client. */
    val userAgent: String,
    /** Unix seconds after which the URL must be resolved again. */
    val cacheUntil: Long,
) {
    override fun toString(): String = "YtmStream($videoId, $mime/$codec, ${bitrateKbps}kbps)"
}

/**
 * Resolves a video id to a stream, per the agreed chain:
 *  1. VISIONOS, anonymous: plain URLs, no JavaScript.
 *  2. Signed in: WEB_REMIX with the signature solved by [YtmDecipher] (Premium itags live here, so
 *     a signed-in High-quality request tries it first).
 *  3. A URL refused mid-track (HTTP 403) is dropped with [invalidate] and resolved again by the
 *     data source, which resumes at the same byte.
 */
class YtmStreamResolver(
    private val auth: YtmAuthStore,
    private val client: InnertubeClient,
    private val decipher: YtmDecipher,
) {
    private data class Key(val videoId: String, val quality: String, val epoch: Int)

    private data class VideoKey(val videoId: String, val maxHeight: Int, val epoch: Int)

    private val videoCache = object : LinkedHashMap<VideoKey, YtmStream>(8, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<VideoKey, YtmStream>?) = size > VIDEO_CACHE_SIZE
    }

    private val cache = object : LinkedHashMap<Key, YtmStream>(16, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<Key, YtmStream>?) = size > CACHE_SIZE
    }

    @WorkerThread
    fun resolve(videoId: String, quality: String): YtmStream {
        val key = Key(videoId, quality, auth.epoch)
        synchronized(cache) {
            cache[key]?.let { if (nowUnix() < it.cacheUntil) return it else cache.remove(key) }
        }
        val signedIn = auth.current != null && !auth.expired.value
        val canDecipher = signedIn && decipher.supported
        val order = when {
            canDecipher && quality == "high" -> listOf(Path.Remix, Path.Visionos)
            canDecipher -> listOf(Path.Visionos, Path.Remix)
            else -> listOf(Path.Visionos)
        }
        var failure: YtmException? = null
        for (path in order) {
            try {
                val stream = when (path) {
                    Path.Visionos -> viaVisionos(videoId, quality, canDecipher)
                    Path.Remix -> viaRemix(videoId, quality)
                }
                if (stream != null) {
                    synchronized(cache) { cache[key] = stream }
                    return stream
                }
            } catch (e: YtmException) {
                if (failure == null || failure.kind == YtmException.Kind.Offline) failure = e
            } catch (e: Exception) {
                if (failure == null) failure = YtmException(YtmException.Kind.Unplayable, e.message ?: "Could not play this track")
            }
        }
        throw failure ?: YtmException(
            YtmException.Kind.Unplayable,
            if (signedIn) "This track is not available" else "This track needs a YouTube Music sign-in",
        )
    }

    /** Drops cached URLs for [videoId] (a 403 or expiry mid-play). */
    fun invalidate(videoId: String) {
        synchronized(cache) { cache.keys.removeAll { it.videoId == videoId } }
        synchronized(videoCache) { videoCache.keys.removeAll { it.videoId == videoId } }
    }

    fun clear() {
        synchronized(cache) { cache.clear() }
        synchronized(videoCache) { videoCache.clear() }
    }

    private enum class Path { Visionos, Remix }

    private fun viaVisionos(videoId: String, quality: String, canDecipher: Boolean): YtmStream? {
        val info = ytmAnalyzePlayer(client.visionosPlayer(videoId), videoId, quality, false)
        failIfUnplayable(info)
        val audio = info.audio ?: return null
        var url = audio.url ?: return null
        if (audio.needsN && canDecipher) {
            // Unsolved `n` throttles to ~50 KB/s; solving it is worth the sandbox when available.
            url = runCatching { decipher.solve(videoId, YtmCipherInfo(url, "", "sig")) }.getOrDefault(url)
        }
        return stream(videoId, url, info, YtmClients.VISIONOS.userAgent)
    }

    private fun viaRemix(videoId: String, quality: String): YtmStream? {
        val sts = decipher.signatureTimestamp(videoId)
        val info = ytmAnalyzePlayer(client.webRemixPlayer(videoId, sts), videoId, quality, true)
        failIfUnplayable(info)
        val audio = info.audio ?: return null
        val url = when {
            audio.cipher != null -> decipher.solve(videoId, audio.cipher!!)
            audio.url != null && audio.needsN -> decipher.solve(videoId, YtmCipherInfo(audio.url!!, "", "sig"))
            else -> audio.url ?: return null
        }
        return stream(videoId, url, info, YtmHttp.WEB_USER_AGENT)
    }

    private fun stream(videoId: String, url: String, info: YtmPlayerInfo, ua: String): YtmStream {
        val a = info.audio!!
        return YtmStream(
            videoId = videoId,
            url = url,
            itag = a.itag.toInt(),
            contentLength = a.contentLength?.toLong(),
            mime = a.mime,
            codec = a.codec,
            sampleRate = a.sampleRate.toInt(),
            bitrateKbps = a.abrKbps.toInt(),
            loudnessDb = info.loudnessDb,
            premium = a.isPremium,
            userAgent = ua,
            cacheUntil = ytmStreamCacheUntil(url, nowUnix().toULong()).toLong(),
        )
    }

    private fun failIfUnplayable(info: YtmPlayerInfo) {
        when (val p = info.playability) {
            YtmPlayabilityInfo.Ok -> {}
            YtmPlayabilityInfo.Live -> throw YtmException(YtmException.Kind.Unplayable, "Live streams are not supported")
            is YtmPlayabilityInfo.LoginRequired ->
                throw YtmException(YtmException.Kind.Unplayable, p.reason.ifBlank { "Sign in to play this track" })
            is YtmPlayabilityInfo.BotCheck ->
                throw YtmException(YtmException.Kind.Unplayable, "YouTube asked to confirm you are not a bot; try again later or sign in")
            is YtmPlayabilityInfo.Unplayable ->
                throw YtmException(YtmException.Kind.Unplayable, p.reason.ifBlank { "This track is not available" })
            is YtmPlayabilityInfo.Error ->
                throw YtmException(YtmException.Kind.Unplayable, p.reason.ifBlank { "This track is not available" })
        }
    }

    /** A music video's picture stream (no sound: the audio keeps playing from the main player). */
    @WorkerThread
    fun resolveVideo(videoId: String, maxHeight: Int): YtmStream {
        val key = VideoKey(videoId, maxHeight, auth.epoch)
        synchronized(videoCache) {
            videoCache[key]?.let { if (nowUnix() < it.cacheUntil) return it else videoCache.remove(key) }
        }
        val stream = try {
            pickVideo(videoId, maxHeight)
        } catch (e: YtmException) {
            throw e
        } catch (e: Exception) {
            // Decipher and parser failures are not YtmExceptions; the data source only surfaces those.
            throw YtmException(YtmException.Kind.Unplayable, e.message ?: "Could not play this music video")
        }
        synchronized(videoCache) { videoCache[key] = stream }
        return stream
    }

    private fun pickVideo(videoId: String, maxHeight: Int): YtmStream {
        val raw = client.visionosPlayer(videoId)
        // Same playability gate as audio; the quality argument is irrelevant to it.
        failIfUnplayable(ytmAnalyzePlayer(raw, videoId, "high", false))
        val plain = ytmPickVideo(raw, maxHeight.toUInt(), false)
        if (plain?.url != null) {
            return videoStream(videoId, plain.url!!, plain.itag.toInt(), plain.mime, YtmClients.VISIONOS.userAgent)
        }
        if (auth.current != null && !auth.expired.value && decipher.supported) {
            val sts = decipher.signatureTimestamp(videoId)
            val remix = client.webRemixPlayer(videoId, sts)
            failIfUnplayable(ytmAnalyzePlayer(remix, videoId, "high", true))
            val v = ytmPickVideo(remix, maxHeight.toUInt(), true)
            val url = when {
                v?.cipher != null -> decipher.solve(videoId, v.cipher!!)
                v?.url != null -> v.url!!
                else -> null
            }
            if (v != null && url != null) {
                return videoStream(videoId, url, v.itag.toInt(), v.mime, YtmHttp.WEB_USER_AGENT)
            }
        }
        throw YtmException(YtmException.Kind.Unplayable, "No music video stream is available")
    }

    private fun videoStream(videoId: String, url: String, itag: Int, mime: String, ua: String) = YtmStream(
        videoId, url, itag, null, mime, "", 0, 0, null, false,
        ua, ytmStreamCacheUntil(url, nowUnix().toULong()).toLong(),
    )

    private fun nowUnix(): Long = System.currentTimeMillis() / 1000

    private companion object {
        const val CACHE_SIZE = 48
        const val VIDEO_CACHE_SIZE = 8
    }
}
