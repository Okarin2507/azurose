package dev.okarin.azurose.playback

import androidx.media3.common.C
import androidx.media3.common.PlaybackException
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSourceException
import java.io.File
import java.io.IOException
import java.io.InterruptedIOException
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.channels.FileChannel
import java.util.concurrent.ExecutorService
import java.util.concurrent.Future

/**
 * Bounded contiguous prefix buffer (`0 until bufferedBytes`) for a single audio stream.
 *
 * The opening [memoryHeadBytes] (256 KiB by default, ~8 s of 256 kbps audio + container headers)
 * live in RAM so initial track start performs zero flash I/O on the engine or player thread.
 * Bytes beyond [memoryHeadBytes] spill lazily into a temporary file via [FileChannel], keeping
 * heap usage bounded while still serving full-track seeks and preloaded next tracks from disk.
 * All methods must be called under the owning [CachedGooglevideoEntry]'s monitor.
 */
internal class StreamTempBuffer(
    internal val file: File,
    private val maxBytes: Long = DEFAULT_MAX_ENTRY_BYTES,
    memoryHeadBytes: Int = DEFAULT_MEMORY_HEAD_BYTES,
) {
    private val headCapacity: Int = minOf(maxBytes, memoryHeadBytes.coerceAtLeast(0).toLong()).toInt()
    private var head: ByteArray? = if (headCapacity > 0) ByteArray(headCapacity) else null
    private var headBytes: Int = 0
    private var raf: RandomAccessFile? = null
    private var channel: FileChannel? = null
    private var closed: Boolean = false

    var bufferedBytes: Long = 0L
        private set

    @Throws(IOException::class)
    private fun ensureDiskChannel(): FileChannel {
        channel?.let { return it }
        file.parentFile?.let { parent ->
            if (!parent.exists()) parent.mkdirs()
        }
        val opened = RandomAccessFile(file, "rw")
        raf = opened
        val ch = opened.channel
        channel = ch
        return ch
    }

    /**
     * Appends contiguous bytes starting at [offset]. Any prefix already stored is skipped;
     * non-contiguous offsets beyond [bufferedBytes] are ignored.
     */
    @Throws(IOException::class)
    fun append(offset: Long, data: ByteArray, length: Int): Long {
        if (closed || length <= 0 || offset < 0L) return bufferedBytes
        val endOffset = offset + length.toLong()
        if (offset > bufferedBytes || endOffset <= bufferedBytes) return bufferedBytes
        var srcOff = (bufferedBytes - offset).toInt()
        val availableRoom = (maxBytes - bufferedBytes).coerceAtLeast(0L)
        var remaining = minOf((length - srcOff).toLong(), availableRoom).toInt()
        if (remaining <= 0) return bufferedBytes

        val headBuf = head
        if (headBuf != null && headBytes < headCapacity) {
            val toHead = minOf(remaining, headCapacity - headBytes)
            System.arraycopy(data, srcOff, headBuf, headBytes, toHead)
            headBytes += toHead
            srcOff += toHead
            remaining -= toHead
            bufferedBytes += toHead.toLong()
        }
        if (remaining > 0) {
            val ch = ensureDiskChannel()
            val buf = ByteBuffer.wrap(data, srcOff, remaining)
            var filePos = bufferedBytes - headBytes.toLong()
            while (buf.hasRemaining()) {
                val written = ch.write(buf, filePos).toLong()
                filePos += written
                bufferedBytes += written
            }
        }
        return bufferedBytes
    }

    /**
     * Reads up to [length] buffered bytes starting at [offset] into [dest]. Returns `0` when
     * [offset] is outside `0 until bufferedBytes` or the buffer is closed.
     */
    @Throws(IOException::class)
    fun read(offset: Long, dest: ByteArray, destOffset: Int, length: Int): Int {
        if (closed || offset < 0L || offset >= bufferedBytes || length <= 0) return 0
        val count = minOf(length.toLong(), bufferedBytes - offset).toInt()
        var totalRead = 0
        var pos = offset

        val headBuf = head
        if (headBuf != null && pos < headBytes.toLong()) {
            val fromHead = minOf(count, (headBytes.toLong() - pos).toInt())
            System.arraycopy(headBuf, pos.toInt(), dest, destOffset, fromHead)
            totalRead += fromHead
            pos += fromHead.toLong()
        }
        if (totalRead < count) {
            val ch = channel ?: return totalRead
            val buf = ByteBuffer.wrap(dest, destOffset + totalRead, count - totalRead)
            var filePos = pos - headBytes.toLong()
            while (buf.hasRemaining()) {
                val n = ch.read(buf, filePos)
                if (n <= 0) break
                filePos += n.toLong()
                totalRead += n
            }
        }
        return totalRead
    }

    fun closeAndDelete() {
        if (closed) return
        closed = true
        head = null
        headBytes = 0
        channel = null
        raf?.let { opened ->
            raf = null
            runCatching { opened.close() }
        }
        if (file.exists()) {
            runCatching { file.delete() }
        }
    }

    companion object {
        internal const val DEFAULT_MAX_ENTRY_BYTES: Long = 64L shl 20
        internal const val DEFAULT_MEMORY_HEAD_BYTES: Int = 256 * 1024
    }
}

/**
 * Single-flight disk-buffered `googlevideo.com` audio stream entry.
 *
 * A single background pump downloads sequential [chunkBytes] Range chunks into [StreamTempBuffer]
 * until EOF (or [maxBytes]), notifying any active [CachedGooglevideoReader] as bytes arrive and
 * invoking [onFullyLoaded] once the entire stream is cached on disk.
 *
 * Reference counting ensures the temporary file is never closed or deleted while an ExoPlayer
 * reader or the pump thread still holds it.
 */
@UnstableApi
internal class CachedGooglevideoEntry(
    val url: String,
    file: File,
    private val transportFactory: () -> GooglevideoRangeTransport,
    private val chunkBytes: Long = GooglevideoDataSource.CHUNK_BYTES,
    private val maxBytes: Long = StreamTempBuffer.DEFAULT_MAX_ENTRY_BYTES,
    private val onFullyLoaded: (CachedGooglevideoEntry) -> Unit = {},
    private val onPumpWarning: (String) -> Unit = {},
    private val retryBackoffMs: LongArray = DEFAULT_RETRY_BACKOFF_MS,
    memoryHeadBytes: Int = StreamTempBuffer.DEFAULT_MEMORY_HEAD_BYTES,
) {
    private val lock = Object()
    private val buffer = StreamTempBuffer(file, maxBytes, memoryHeadBytes)

    private var totalLength: Long = C.LENGTH_UNSET.toLong()
    private var responseHeaders: Map<String, List<String>> = emptyMap()
    private var fullyLoaded: Boolean = false
    private var capReached: Boolean = false
    private var pumpError: IOException? = null
    private var pumpRunning: Boolean = false
    private var cancelled: Boolean = false
    private var evicted: Boolean = false
    private var activeReaders: Int = 0
    private var pumpFuture: Future<*>? = null

    val isFullyLoaded: Boolean
        get() = synchronized(lock) { fullyLoaded }

    val bufferedByteCount: Long
        get() = synchronized(lock) { buffer.bufferedBytes }

    fun tryRetain(): Boolean = synchronized(lock) {
        if (evicted) return false
        activeReaders++
        true
    }

    fun release() {
        synchronized(lock) {
            activeReaders = (activeReaders - 1).coerceAtLeast(0)
            maybeDestroyLocked()
        }
    }

    fun evict() {
        val futureToCancel: Future<*>?
        synchronized(lock) {
            if (evicted) return
            evicted = true
            cancelled = true
            futureToCancel = pumpFuture
            lock.notifyAll()
            maybeDestroyLocked()
        }
        futureToCancel?.cancel(true)
    }

    fun startPrefill(executor: ExecutorService) {
        synchronized(lock) {
            if (evicted || fullyLoaded || capReached || pumpRunning || pumpError != null) return
            cancelled = false
            pumpRunning = true
            val future = try {
                executor.submit { runPump() }
            } catch (_: Throwable) {
                pumpRunning = false
                lock.notifyAll()
                maybeDestroyLocked()
                return
            }
            pumpFuture = future
        }
    }

    internal fun createReader(executor: ExecutorService): CachedGooglevideoReader =
        CachedGooglevideoReader(
            entry = this,
            executor = executor,
            transportFactory = transportFactory,
            chunkBytes = chunkBytes,
        )

    private fun runPump() {
        var notifyCompleted = false
        var attempt = 0
        try {
            val scratch = ByteArray(PUMP_READ_BUFFER_BYTES)
            while (true) {
                if (Thread.currentThread().isInterrupted) return
                val resumeOffset = synchronized(lock) {
                    if (evicted || cancelled) return
                    buffer.bufferedBytes
                }
                val transport = transportFactory()
                val stream = GooglevideoChunkStream(transport, chunkBytes)
                var retryAfterMs: Long? = null
                try {
                    val remainingLength = try {
                        stream.open(
                            url = url,
                            position = resumeOffset,
                            length = C.LENGTH_UNSET.toLong(),
                            flags = 0,
                        )
                    } catch (e: IOException) {
                        if (resumeOffset > 0L && transport.isOutOfRangeError(e)) {
                            synchronized(lock) {
                                if (!evicted && !cancelled) {
                                    totalLength = resumeOffset
                                    fullyLoaded = true
                                    notifyCompleted = true
                                    lock.notifyAll()
                                }
                            }
                            return
                        }
                        throw e
                    }
                    synchronized(lock) {
                        if (evicted || cancelled) return
                        if (remainingLength != C.LENGTH_UNSET.toLong()) {
                            val computedTotal = resumeOffset + remainingLength
                            if (totalLength == C.LENGTH_UNSET.toLong() || computedTotal < totalLength) {
                                totalLength = computedTotal
                            }
                        }
                        if (responseHeaders.isEmpty() && stream.responseHeaders.isNotEmpty()) {
                            responseHeaders = stream.responseHeaders
                        }
                        if (totalLength != C.LENGTH_UNSET.toLong() && buffer.bufferedBytes >= totalLength) {
                            fullyLoaded = true
                            notifyCompleted = true
                        }
                        lock.notifyAll()
                    }
                    if (notifyCompleted) return

                    var writePos = resumeOffset
                    while (true) {
                        if (Thread.currentThread().isInterrupted) return
                        synchronized(lock) {
                            if (evicted || cancelled) return
                        }
                        val n = stream.read(scratch, 0, scratch.size)
                        if (n == C.RESULT_END_OF_INPUT) {
                            synchronized(lock) {
                                if (!evicted && !cancelled) {
                                    totalLength = buffer.bufferedBytes
                                    fullyLoaded = true
                                    notifyCompleted = true
                                    lock.notifyAll()
                                }
                            }
                            return
                        }
                        if (n == 0) continue
                        var reachedCap = false
                        synchronized(lock) {
                            if (evicted || cancelled) return
                            val after = buffer.append(writePos, scratch, n)
                            writePos += n.toLong()
                            if (totalLength != C.LENGTH_UNSET.toLong() && after >= totalLength) {
                                fullyLoaded = true
                                notifyCompleted = true
                            } else if (after >= maxBytes) {
                                capReached = true
                                reachedCap = true
                            }
                            lock.notifyAll()
                        }
                        if (notifyCompleted || reachedCap) return
                    }
                } catch (e: IOException) {
                    val stopped = Thread.currentThread().isInterrupted || synchronized(lock) {
                        evicted || cancelled
                    }
                    if (stopped) return
                    val currentOffset = synchronized(lock) { buffer.bufferedBytes }
                    if (attempt < retryBackoffMs.size && transport.isRetryableReadError(e)) {
                        val backoff = retryBackoffMs[attempt]
                        attempt++
                        onPumpWarning(
                            "Stream cache pump retry $attempt/${retryBackoffMs.size} at byte $currentOffset: " +
                                "${e.message ?: e.javaClass.simpleName}",
                        )
                        retryAfterMs = backoff
                    } else {
                        onPumpWarning(
                            "Stream cache pump failed at byte $currentOffset: " +
                                "${e.message ?: e.javaClass.simpleName}",
                        )
                        synchronized(lock) {
                            if (!evicted && !cancelled) {
                                pumpError = e
                                lock.notifyAll()
                            }
                        }
                        return
                    }
                } finally {
                    stream.close()
                }
                val delayMs = retryAfterMs ?: return
                if (delayMs > 0L) {
                    try {
                        Thread.sleep(delayMs)
                    } catch (_: InterruptedException) {
                        Thread.currentThread().interrupt()
                        return
                    }
                }
            }
        } finally {
            synchronized(lock) {
                pumpRunning = false
                pumpFuture = null
                lock.notifyAll()
                maybeDestroyLocked()
            }
            if (notifyCompleted) {
                onFullyLoaded(this)
            }
        }
    }

    private fun maybeDestroyLocked() {
        if (evicted && activeReaders == 0 && !pumpRunning) {
            buffer.closeAndDelete()
        }
    }

    internal data class OpenResult(
        val useFallback: Boolean,
        val totalLength: Long,
        val responseHeaders: Map<String, List<String>>,
    )

    @Throws(IOException::class)
    internal fun awaitOpenAt(position: Long, executor: ExecutorService): OpenResult {
        synchronized(lock) {
            if (evicted) return OpenResult(useFallback = true, C.LENGTH_UNSET.toLong(), emptyMap())
            if (position > buffer.bufferedBytes + SEEK_BYPASS_BYTES) {
                return OpenResult(useFallback = true, totalLength, responseHeaders)
            }
            if (capReached && position >= buffer.bufferedBytes) {
                return OpenResult(useFallback = true, totalLength, responseHeaders)
            }
        }
        startPrefill(executor)
        synchronized(lock) {
            while (true) {
                if (evicted) return OpenResult(useFallback = true, C.LENGTH_UNSET.toLong(), emptyMap())
                if (position < buffer.bufferedBytes) {
                    return OpenResult(useFallback = false, totalLength, responseHeaders)
                }
                if (fullyLoaded) {
                    if (totalLength != C.LENGTH_UNSET.toLong() && position > totalLength) {
                        throw DataSourceException(PlaybackException.ERROR_CODE_IO_READ_POSITION_OUT_OF_RANGE)
                    }
                    return OpenResult(useFallback = false, totalLength, responseHeaders)
                }
                if (capReached || pumpError != null) {
                    return OpenResult(useFallback = true, totalLength, responseHeaders)
                }
                if (!pumpRunning) {
                    return OpenResult(useFallback = true, totalLength, responseHeaders)
                }
                try {
                    lock.wait(WAIT_SLICE_MS)
                } catch (e: InterruptedException) {
                    Thread.currentThread().interrupt()
                    throw InterruptedIOException("Interrupted while waiting for buffered stream").apply {
                        initCause(e)
                    }
                }
            }
        }
    }

    /**
     * Reads buffered bytes at [position], waiting for the single-flight pump if needed.
     * Returns `READ_NEEDS_FALLBACK` when the caller should transparently continue via a direct
     * [GooglevideoChunkStream] (e.g. cache evicted, cap reached, or pump hit an error).
     */
    @Throws(IOException::class)
    internal fun readBlocking(
        position: Long,
        dest: ByteArray,
        destOffset: Int,
        length: Int,
        executor: ExecutorService,
    ): Int {
        while (true) {
            var shouldStartPump = false
            synchronized(lock) {
                if (position < buffer.bufferedBytes) {
                    val n = buffer.read(position, dest, destOffset, length)
                    if (n > 0) return n
                }
                if (fullyLoaded) return C.RESULT_END_OF_INPUT
                if (evicted || capReached || pumpError != null) return READ_NEEDS_FALLBACK
                if (!pumpRunning) {
                    shouldStartPump = true
                } else {
                    try {
                        lock.wait(WAIT_SLICE_MS)
                    } catch (e: InterruptedException) {
                        Thread.currentThread().interrupt()
                        throw InterruptedIOException("Interrupted while reading buffered stream").apply {
                            initCause(e)
                        }
                    }
                }
            }
            if (shouldStartPump) {
                startPrefill(executor)
                synchronized(lock) {
                    if (!pumpRunning && !fullyLoaded && position >= buffer.bufferedBytes) {
                        return READ_NEEDS_FALLBACK
                    }
                }
            }
        }
    }

    companion object {
        private const val PUMP_READ_BUFFER_BYTES = 64 * 1024
        private const val WAIT_SLICE_MS = 250L
        internal val DEFAULT_RETRY_BACKOFF_MS: LongArray = longArrayOf(200L, 600L)

        /** Seeks further than 2 MiB ahead of the buffered prefix bypass the prefix wait. */
        internal const val SEEK_BYPASS_BYTES: Long = 2L shl 20

        internal const val READ_NEEDS_FALLBACK: Int = -2
    }
}

/**
 * Per-DataSource reader backed by a retained [CachedGooglevideoEntry], with transparent fallback
 * to a direct [GooglevideoChunkStream] for far-ahead seeks, streams over the buffer cap, or
 * mid-playback entry eviction.
 */
@UnstableApi
internal class CachedGooglevideoReader(
    private val entry: CachedGooglevideoEntry,
    private val executor: ExecutorService,
    private val transportFactory: () -> GooglevideoRangeTransport,
    private val chunkBytes: Long = GooglevideoDataSource.CHUNK_BYTES,
) {
    private var position: Long = 0L
    private var end: Long = C.LENGTH_UNSET.toLong()
    private var callerHeaders: Map<String, String> = emptyMap()
    private var requestFlags: Int = 0
    private var fallback: GooglevideoChunkStream? = null
    private var released: Boolean = false

    var responseHeaders: Map<String, List<String>> = emptyMap()
        private set

    @Throws(IOException::class)
    fun open(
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
        this.position = position
        this.callerHeaders = callerHeaders
        this.requestFlags = flags
        this.end = if (length == C.LENGTH_UNSET.toLong()) {
            C.LENGTH_UNSET.toLong()
        } else {
            if (Long.MAX_VALUE - position < length) Long.MAX_VALUE else position + length
        }
        if (length == 0L) return 0L

        val openRes = entry.awaitOpenAt(position, executor)
        if (openRes.useFallback) {
            return openFallback(position, length)
        }
        responseHeaders = openRes.responseHeaders
        if (openRes.totalLength != C.LENGTH_UNSET.toLong()) {
            if (end == C.LENGTH_UNSET.toLong() || openRes.totalLength < end) {
                end = openRes.totalLength
            }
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
        fallback?.let { return it.read(buffer, offset, length) }
        if (end != C.LENGTH_UNSET.toLong() && position >= end) return C.RESULT_END_OF_INPUT
        val want = if (end == C.LENGTH_UNSET.toLong()) {
            length
        } else {
            minOf(length.toLong(), (end - position).coerceAtLeast(0L)).toInt()
        }
        if (want <= 0) return C.RESULT_END_OF_INPUT
        val n = entry.readBlocking(position, buffer, offset, want, executor)
        if (n == CachedGooglevideoEntry.READ_NEEDS_FALLBACK) {
            val remaining = if (end == C.LENGTH_UNSET.toLong()) {
                C.LENGTH_UNSET.toLong()
            } else {
                (end - position).coerceAtLeast(0L)
            }
            openFallback(position, remaining)
            return fallback!!.read(buffer, offset, want)
        }
        if (n > 0) {
            position += n.toLong()
        }
        return n
    }

    fun close() {
        fallback?.close()
        fallback = null
        if (!released) {
            released = true
            entry.release()
        }
    }

    @Throws(IOException::class)
    private fun openFallback(pos: Long, len: Long): Long {
        val stream = GooglevideoChunkStream(transportFactory(), chunkBytes)
        try {
            val openedLength = stream.open(
                url = entry.url,
                position = pos,
                length = len,
                callerHeaders = callerHeaders,
                flags = requestFlags,
            )
            fallback = stream
            responseHeaders = stream.responseHeaders
            return openedLength
        } catch (e: IOException) {
            stream.close()
            throw e
        }
    }
}
