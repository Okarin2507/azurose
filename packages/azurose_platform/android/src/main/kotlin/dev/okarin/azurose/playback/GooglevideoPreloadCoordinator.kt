package dev.okarin.azurose.playback

import androidx.media3.common.util.UnstableApi
import java.io.File
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong

/**
 * Coordinates on-disk buffering for the active audio stream and background preloading of the
 * queued next audio stream.
 *
 * Preloading the next stream starts only after the active stream reaches 100% completion, so the
 * active track never competes with the upcoming one for bandwidth. When the user skips ahead or
 * the player advances gaplessly into the preloaded URL, the next entry is promoted to current and
 * served straight from disk.
 */
@UnstableApi
internal class GooglevideoPreloadCoordinator(
    private val cacheDir: File,
    private val transportFactory: () -> GooglevideoRangeTransport,
    private val chunkBytes: Long = GooglevideoDataSource.CHUNK_BYTES,
    private val maxEntryBytes: Long = StreamTempBuffer.DEFAULT_MAX_ENTRY_BYTES,
    private val onWarning: (String) -> Unit = {},
    private val retryBackoffMs: LongArray = CachedGooglevideoEntry.DEFAULT_RETRY_BACKOFF_MS,
    private val videoHeadBytes: Long = DEFAULT_VIDEO_HEAD_BYTES,
    private val videoAudioHeadBytes: Long = DEFAULT_VIDEO_AUDIO_HEAD_BYTES,
    purgeAsync: Boolean = false,
    private val memoryHeadBytes: Int = StreamTempBuffer.DEFAULT_MEMORY_HEAD_BYTES,
) {
    private val lock = Object()
    private val instancePrefix = "$BUF_PREFIX${java.util.UUID.randomUUID().toString().take(8)}-"
    private val fileCounter = AtomicLong(0L)
    private val threadCounter = AtomicInteger(0)
    private val executor: ExecutorService = Executors.newCachedThreadPool { runnable ->
        Thread(runnable, "azurose-ytm-preload-${threadCounter.incrementAndGet()}").apply {
            isDaemon = true
        }
    }

    private var currentEntry: CachedGooglevideoEntry? = null
    private var nextEntry: CachedGooglevideoEntry? = null
    private var currentVideoEntry: CachedGooglevideoEntry? = null
    private var currentVideoAudioEntry: CachedGooglevideoEntry? = null
    private var pendingNextUrl: String? = null
    private var suppressNextPreload: Boolean = false
    private var shutDown: Boolean = false

    init {
        if (purgeAsync) {
            runCatching { executor.execute(::prepareAndPurgeCacheDir) }
        } else {
            prepareAndPurgeCacheDir()
        }
    }

    /**
     * Registers the active audio-only `googlevideo.com` URL (or `null` for local/video/stop).
     *
     * Pass [suppressNextPreload] = `true` while an untracked network stream (such as an adaptive
     * music video `StreamWithVideo`) is active so background audio preloading of the next queue
     * item does not compete with the active video stream for bandwidth.
     */
    fun setCurrentAudioUrl(url: String?, suppressNextPreload: Boolean = false) {
        val validUrl = url?.takeIf(::isGooglevideoHttpsUrl)
        val toEvict = mutableListOf<CachedGooglevideoEntry>()
        var entryToStart: CachedGooglevideoEntry? = null
        var nextToStart: CachedGooglevideoEntry? = null

        synchronized(lock) {
            if (shutDown) return
            evictVideoEntriesLocked(toEvict)
            if (validUrl == null) {
                this.suppressNextPreload = suppressNextPreload
                currentEntry?.let { toEvict += it }
                currentEntry = null
                nextEntry?.let { toEvict += it }
                nextEntry = null
                pendingNextUrl = null
            } else {
                this.suppressNextPreload = false
                if (currentEntry?.url == validUrl) {
                    entryToStart = currentEntry
                } else if (nextEntry?.url == validUrl) {
                    // Promote the preloaded next track directly into current without losing bytes.
                    currentEntry?.let { toEvict += it }
                    val promoted = nextEntry!!
                    currentEntry = promoted
                    nextEntry = null
                    if (pendingNextUrl == validUrl) {
                        pendingNextUrl = null
                    }
                    entryToStart = promoted
                    if (promoted.isFullyLoaded) {
                        nextToStart = ensureNextEntryLocked()
                    }
                } else {
                    currentEntry?.let { toEvict += it }
                    // Drop any unrelated next preload so the newly active track gets full speed.
                    nextEntry?.let { toEvict += it }
                    nextEntry = null
                    val created = createEntryLocked(validUrl)
                    currentEntry = created
                    entryToStart = created
                }
            }
        }

        toEvict.forEach { it.evict() }
        entryToStart?.startPrefill(executor)
        nextToStart?.startPrefill(executor)
    }

    /**
     * Registers an active adaptive music video (`StreamWithVideo`), pre-buffering a bounded head
     * window of both [videoUrl] and [audioUrl] in parallel while suppressing next-track audio
     * preloads so the active MV never competes with queued tracks for bandwidth.
     */
    fun setCurrentVideoUrls(videoUrl: String?, audioUrl: String?) {
        val validVideo = videoUrl?.takeIf(::isGooglevideoHttpsUrl)
        val validAudio = audioUrl?.takeIf(::isGooglevideoHttpsUrl)?.takeIf { it != validVideo }
        val toEvict = mutableListOf<CachedGooglevideoEntry>()
        var videoToStart: CachedGooglevideoEntry? = null
        var audioToStart: CachedGooglevideoEntry? = null

        synchronized(lock) {
            if (shutDown) return
            suppressNextPreload = true
            currentEntry?.let { toEvict += it }
            currentEntry = null
            nextEntry?.let { toEvict += it }
            nextEntry = null
            pendingNextUrl = null

            if (validVideo == null) {
                currentVideoEntry?.let { toEvict += it }
                currentVideoEntry = null
            } else if (currentVideoEntry?.url == validVideo) {
                videoToStart = currentVideoEntry
            } else {
                currentVideoEntry?.let { toEvict += it }
                val created = createEntryLocked(validVideo, maxBytes = videoHeadBytes)
                currentVideoEntry = created
                videoToStart = created
            }

            if (validAudio == null) {
                currentVideoAudioEntry?.let { toEvict += it }
                currentVideoAudioEntry = null
            } else if (currentVideoAudioEntry?.url == validAudio) {
                audioToStart = currentVideoAudioEntry
            } else {
                currentVideoAudioEntry?.let { toEvict += it }
                val created = createEntryLocked(validAudio, maxBytes = videoAudioHeadBytes)
                currentVideoAudioEntry = created
                audioToStart = created
            }
        }

        toEvict.forEach { it.evict() }
        videoToStart?.startPrefill(executor)
        audioToStart?.startPrefill(executor)
    }

    /** Registers the queued next audio-only `googlevideo.com` URL (or `null` to clear). */
    fun setNextAudioUrl(url: String?) {
        val validUrl = url?.takeIf(::isGooglevideoHttpsUrl)
        var toEvict: CachedGooglevideoEntry? = null
        var nextToStart: CachedGooglevideoEntry? = null

        synchronized(lock) {
            if (shutDown) return
            pendingNextUrl = validUrl
            if (validUrl == null || validUrl == currentEntry?.url) {
                toEvict = nextEntry
                nextEntry = null
            } else {
                if (nextEntry != null && nextEntry?.url != validUrl) {
                    toEvict = nextEntry
                    nextEntry = null
                }
                val active = currentEntry
                if (!suppressNextPreload && (active == null || active.isFullyLoaded)) {
                    nextToStart = ensureNextEntryLocked()
                }
            }
        }

        toEvict?.evict()
        nextToStart?.startPrefill(executor)
    }

    /**
     * Promotes the queued next entry into current after an automatic gapless ExoPlayer window
     * transition. Any previous current entry is evicted cleanly. Pass [suppressNextPreload] =
     * `true` when the promoted item is a `StreamWithVideo` MV so subsequent next-track audio
     * preloading stays suppressed while video streams.
     */
    fun promoteNextToCurrent(expectedUrl: String? = null, suppressNextPreload: Boolean = false) {
        val toEvict = mutableListOf<CachedGooglevideoEntry>()
        var entryToStart: CachedGooglevideoEntry? = null

        synchronized(lock) {
            if (shutDown) return
            evictVideoEntriesLocked(toEvict)
            val targetUrl = if (suppressNextPreload) {
                null
            } else {
                expectedUrl?.takeIf(::isGooglevideoHttpsUrl) ?: pendingNextUrl
            }
            this.suppressNextPreload = suppressNextPreload && targetUrl == null
            if (targetUrl != null && nextEntry?.url == targetUrl) {
                currentEntry?.let { toEvict += it }
                currentEntry = nextEntry
                nextEntry = null
                pendingNextUrl = null
                entryToStart = currentEntry
            } else if (targetUrl != null && currentEntry?.url != targetUrl) {
                currentEntry?.let { toEvict += it }
                nextEntry?.let { toEvict += it }
                nextEntry = null
                pendingNextUrl = null
                val created = createEntryLocked(targetUrl)
                currentEntry = created
                entryToStart = created
            } else if (targetUrl == null) {
                currentEntry?.let { toEvict += it }
                currentEntry = null
                nextEntry?.let { toEvict += it }
                nextEntry = null
                pendingNextUrl = null
            }
        }

        toEvict.forEach { it.evict() }
        entryToStart?.startPrefill(executor)
    }

    /** Retains and returns the matching cached entry for [url], if tracked by this coordinator. */
    fun acquireReader(url: String): CachedGooglevideoReader? {
        val entry = synchronized(lock) {
            if (shutDown) return null
            val candidate = when {
                currentEntry?.url == url -> currentEntry
                nextEntry?.url == url -> nextEntry
                currentVideoEntry?.url == url -> currentVideoEntry
                currentVideoAudioEntry?.url == url -> currentVideoAudioEntry
                else -> null
            }
            if (candidate != null && candidate.tryRetain()) candidate else null
        } ?: return null
        return entry.createReader(executor)
    }

    /** Drops active and next entries (e.g. on `stop()`). */
    fun clear() {
        val toEvict = mutableListOf<CachedGooglevideoEntry>()
        synchronized(lock) {
            suppressNextPreload = false
            evictVideoEntriesLocked(toEvict)
            currentEntry?.let { toEvict += it }
            currentEntry = null
            nextEntry?.let { toEvict += it }
            nextEntry = null
            pendingNextUrl = null
        }
        toEvict.forEach { it.evict() }
    }

    /** Evicts all entries and shuts down background preload threads (on backend `shutdown()`). */
    fun shutdown() {
        val toEvict = mutableListOf<CachedGooglevideoEntry>()
        synchronized(lock) {
            if (shutDown) return
            shutDown = true
            suppressNextPreload = false
            evictVideoEntriesLocked(toEvict)
            currentEntry?.let { toEvict += it }
            currentEntry = null
            nextEntry?.let { toEvict += it }
            nextEntry = null
            pendingNextUrl = null
        }
        toEvict.forEach { it.evict() }
        executor.shutdownNow()
    }

    internal fun isCurrentFullyLoaded(): Boolean = synchronized(lock) {
        currentEntry?.isFullyLoaded == true
    }

    internal fun isNextFullyLoaded(): Boolean = synchronized(lock) {
        nextEntry?.isFullyLoaded == true
    }

    internal fun hasNextEntry(): Boolean = synchronized(lock) { nextEntry != null }

    private fun onEntryFullyLoaded(completed: CachedGooglevideoEntry) {
        val nextToStart = synchronized(lock) {
            if (shutDown || suppressNextPreload || currentEntry !== completed) return
            ensureNextEntryLocked()
        }
        nextToStart?.startPrefill(executor)
    }

    private fun ensureNextEntryLocked(): CachedGooglevideoEntry? {
        val url = pendingNextUrl ?: return null
        if (url == currentEntry?.url) return null
        val existing = nextEntry
        if (existing != null && existing.url == url) return existing
        val created = createEntryLocked(url)
        nextEntry = created
        return created
    }

    private fun evictVideoEntriesLocked(toEvict: MutableList<CachedGooglevideoEntry>) {
        currentVideoEntry?.let { toEvict += it }
        currentVideoEntry = null
        currentVideoAudioEntry?.let { toEvict += it }
        currentVideoAudioEntry = null
    }

    private fun createEntryLocked(
        url: String,
        maxBytes: Long = maxEntryBytes,
    ): CachedGooglevideoEntry {
        val file = File(cacheDir, "$instancePrefix${fileCounter.incrementAndGet()}$BUF_SUFFIX")
        return CachedGooglevideoEntry(
            url = url,
            file = file,
            transportFactory = transportFactory,
            chunkBytes = chunkBytes,
            maxBytes = maxBytes,
            onFullyLoaded = ::onEntryFullyLoaded,
            onPumpWarning = onWarning,
            retryBackoffMs = retryBackoffMs,
            memoryHeadBytes = memoryHeadBytes,
        )
    }

    private fun prepareAndPurgeCacheDir() {
        runCatching {
            if (!cacheDir.exists()) {
                cacheDir.mkdirs()
                return
            }
            if (Thread.currentThread().isInterrupted || synchronized(lock) { shutDown }) return
            cacheDir.listFiles()?.forEach { child ->
                if (Thread.currentThread().isInterrupted || synchronized(lock) { shutDown }) return
                if (child.isFile &&
                    child.name.startsWith(BUF_PREFIX) &&
                    child.name.endsWith(BUF_SUFFIX) &&
                    !child.name.startsWith(instancePrefix)
                ) {
                    child.delete()
                }
            }
        }
    }

    companion object {
        private const val BUF_PREFIX = "stream-"
        private const val BUF_SUFFIX = ".buf"

        /** Head buffer for an active adaptive MV video stream (init + opening seconds). */
        internal const val DEFAULT_VIDEO_HEAD_BYTES: Long = 2L shl 20

        /** Head buffer for an active adaptive MV audio stream (first 1 MiB chunk). */
        internal const val DEFAULT_VIDEO_AUDIO_HEAD_BYTES: Long = 1L shl 20
    }
}
