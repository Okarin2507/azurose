package dev.okarin.azurose.playback

import androidx.media3.common.C
import androidx.media3.common.PlaybackException
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSourceException
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

@UnstableApi
class GooglevideoStreamCacheTest {

    @get:Rule
    val tempFolder = TemporaryFolder()

    @Test
    fun streamTempBufferStaysInRamBelowHeadCapAndSpillsAcrossBoundaryToDisk() {
        val ramOnlyFile = File(tempFolder.root, "buf-ram.buf")
        val ramBuf = StreamTempBuffer(ramOnlyFile, maxBytes = 16L, memoryHeadBytes = 16)
        assertEquals(6L, ramBuf.append(0L, byteArrayOf(1, 2, 3, 4, 5, 6), 6))
        val ramOut = ByteArray(6)
        assertEquals(6, ramBuf.read(0L, ramOut, 0, 6))
        assertArrayEquals(byteArrayOf(1, 2, 3, 4, 5, 6), ramOut)
        assertFalse("opening bytes within RAM head must not touch disk", ramOnlyFile.exists())
        ramBuf.closeAndDelete()

        val file = File(tempFolder.root, "buf-1.buf")
        val buf = StreamTempBuffer(file, maxBytes = 10L, memoryHeadBytes = 4)

        assertEquals(4L, buf.append(0L, byteArrayOf(1, 2, 3, 4), 4))
        assertFalse("file is still lazy while exactly at RAM head capacity", file.exists())
        // Overlapping append skips already-stored prefix and spills into disk.
        assertEquals(7L, buf.append(2L, byteArrayOf(99, 99, 5, 6, 7), 5))
        // Non-contiguous offset beyond bufferedBytes is ignored.
        assertEquals(7L, buf.append(9L, byteArrayOf(8, 9), 2))
        // Exceeding maxBytes clamps at 10.
        assertEquals(10L, buf.append(7L, byteArrayOf(8, 9, 10, 11, 12), 5))

        val out = ByteArray(10)
        assertEquals(10, buf.read(0L, out, 0, 10))
        assertArrayEquals(byteArrayOf(1, 2, 3, 4, 5, 6, 7, 8, 9, 10), out)

        // Cross-boundary read spanning RAM head (index 3) and disk spill (indices 4..6).
        val mid = ByteArray(4)
        assertEquals(4, buf.read(3L, mid, 0, 4))
        assertArrayEquals(byteArrayOf(4, 5, 6, 7), mid)
        assertEquals(0, buf.read(10L, mid, 0, 4))

        assertTrue(file.exists())
        buf.closeAndDelete()
        assertFalse(file.exists())
    }

    @Test
    fun coordinatorPreloadsNextOnlyAfterCurrentFullyLoadsAndPromotesWithoutRefetch() {
        val urlA = "https://rr1---sn-a.googlevideo.com/videoplayback?id=A&c=WEB_REMIX"
        val urlB = "https://rr1---sn-a.googlevideo.com/videoplayback?id=B&c=WEB_REMIX"
        val bytesA = ByteArray(16) { (it + 1).toByte() }
        val bytesB = ByteArray(20) { (it + 100).toByte() }

        val gateA = CountDownLatch(1)
        val startedA = CountDownLatch(1)
        val server = MultiUrlFakeTransport(
            payloads = mapOf(urlA to bytesA, urlB to bytesB),
            gates = mapOf(urlA to (startedA to gateA)),
        )
        val cacheDir = tempFolder.newFolder("stream-cache")
        val stale = File(cacheDir, "stream-999.buf").apply { writeBytes(byteArrayOf(1, 2, 3)) }
        val unrelated = File(cacheDir, "keep-me.txt").apply { writeText("ok") }

        val coordinator = GooglevideoPreloadCoordinator(
            cacheDir = cacheDir,
            transportFactory = { server.createTransport() },
            chunkBytes = 8L,
            maxEntryBytes = 64L,
        )
        try {
            // Stale stream temp files are purged on init; unrelated files stay untouched.
            assertFalse(stale.exists())
            assertTrue(unrelated.exists())

            coordinator.setCurrentAudioUrl(urlA)
            assertTrue("current stream should start buffering", startedA.await(5, TimeUnit.SECONDS))

            // Register next track while current is still mid-download: next MUST NOT start yet.
            coordinator.setNextAudioUrl(urlB)
            Thread.sleep(100)
            assertEquals(0, server.openCount(urlB))
            assertFalse(coordinator.hasNextEntry())

            // Release current stream so it finishes 100%; next should start automatically.
            gateA.countDown()
            waitUntil("current and next streams fully loaded") {
                coordinator.isCurrentFullyLoaded() && coordinator.isNextFullyLoaded()
            }
            val opensBWhenPreloaded = server.openCount(urlB)
            assertTrue(opensBWhenPreloaded > 0)

            // Promote next -> current (user skipped ahead): reading B hits disk with zero new fetches.
            coordinator.setCurrentAudioUrl(urlB)
            val readerB = coordinator.acquireReader(urlB)
            assertNotNull(readerB)
            try {
                assertEquals(bytesB.size.toLong(), readerB!!.open(0L, C.LENGTH_UNSET.toLong()))
                val actualB = readAll(readerB)
                assertArrayEquals(bytesB, actualB)
            } finally {
                readerB?.close()
            }
            assertEquals(
                "promoted track should serve entirely from disk without re-fetching",
                opensBWhenPreloaded,
                server.openCount(urlB),
            )
        } finally {
            coordinator.shutdown()
        }
    }

    @Test
    fun gaplessPromotionAndBackwardSeekServeFromDiskCache() {
        val urlA = "https://rr1---sn-a.googlevideo.com/videoplayback?id=GA&c=VISIONOS"
        val urlB = "https://rr1---sn-a.googlevideo.com/videoplayback?id=GB&c=VISIONOS"
        val bytesA = ByteArray(24) { (it + 10).toByte() }
        val bytesB = ByteArray(24) { (it + 50).toByte() }

        val server = MultiUrlFakeTransport(mapOf(urlA to bytesA, urlB to bytesB))
        val cacheDir = tempFolder.newFolder("gapless-cache")
        val coordinator = GooglevideoPreloadCoordinator(
            cacheDir = cacheDir,
            transportFactory = { server.createTransport() },
            chunkBytes = 8L,
            maxEntryBytes = 64L,
        )
        try {
            coordinator.setCurrentAudioUrl(urlA)
            coordinator.setNextAudioUrl(urlB)
            waitUntil("both A and B buffered") {
                coordinator.isCurrentFullyLoaded() && coordinator.isNextFullyLoaded()
            }

            // Seek inside already-buffered A serves directly from disk.
            val opensA = server.openCount(urlA)
            val seekReader = coordinator.acquireReader(urlA)!!
            try {
                assertEquals(10L, seekReader.open(6L, 10L))
                assertArrayEquals(bytesA.copyOfRange(6, 16), readAll(seekReader))
            } finally {
                seekReader.close()
            }
            assertEquals(opensA, server.openCount(urlA))

            // Gapless transition promotes B to current without re-fetching.
            val opensB = server.openCount(urlB)
            coordinator.promoteNextToCurrent(urlB)
            val readerB = coordinator.acquireReader(urlB)!!
            try {
                assertEquals(bytesB.size.toLong(), readerB.open(0L, C.LENGTH_UNSET.toLong()))
                assertArrayEquals(bytesB, readAll(readerB))
            } finally {
                readerB.close()
            }
            assertEquals(opensB, server.openCount(urlB))
        } finally {
            coordinator.shutdown()
        }
    }

    @Test
    fun readerFallsBackCleanlyWhenStreamExceedsCapOrEntryEvictedMidRead() {
        val urlLarge = "https://rr1---sn-a.googlevideo.com/videoplayback?id=BIG&c=WEB_REMIX"
        val payload = ByteArray(40) { (it + 1).toByte() }
        val server = MultiUrlFakeTransport(mapOf(urlLarge to payload))
        val cacheDir = tempFolder.newFolder("cap-cache")
        // Cap is smaller than payload: first 16 bytes cached on disk, tail falls back seamlessly.
        val coordinator = GooglevideoPreloadCoordinator(
            cacheDir = cacheDir,
            transportFactory = { server.createTransport() },
            chunkBytes = 8L,
            maxEntryBytes = 16L,
        )
        try {
            coordinator.setCurrentAudioUrl(urlLarge)
            val reader = coordinator.acquireReader(urlLarge)!!
            try {
                assertEquals(payload.size.toLong(), reader.open(0L, C.LENGTH_UNSET.toLong()))
                val firstHalf = ByteArray(10)
                var got = 0
                while (got < firstHalf.size) {
                    val n = reader.read(firstHalf, got, firstHalf.size - got)
                    assertTrue(n > 0)
                    got += n
                }
                assertArrayEquals(payload.copyOfRange(0, 10), firstHalf)

                // Evict entry while reader is still open; remainder must complete via fallback
                // without crashing, and the temp file must be removed once the reader closes.
                coordinator.clear()
                val rest = readAll(reader)
                assertArrayEquals(payload.copyOfRange(10, payload.size), rest)
            } finally {
                reader.close()
            }
            waitUntil("evicted temp file cleaned up after reader closed") {
                cacheDir.listFiles().orEmpty().none { it.name.endsWith(".buf") }
            }
        } finally {
            coordinator.shutdown()
        }
    }

    @Test
    fun purgeAsyncDeletesStaleFilesWithoutTouchingActiveInstanceFile() {
        val url = "https://rr1---sn-a.googlevideo.com/videoplayback?id=ASYNC&c=WEB_REMIX"
        val payload = ByteArray(16) { (it + 3).toByte() }
        val server = MultiUrlFakeTransport(mapOf(url to payload))
        val cacheDir = tempFolder.newFolder("async-purge-cache")
        val stale = File(cacheDir, "stream-old.buf").apply { writeBytes(byteArrayOf(1, 2, 3)) }

        val coordinator = GooglevideoPreloadCoordinator(
            cacheDir = cacheDir,
            transportFactory = { server.createTransport() },
            chunkBytes = 8L,
            maxEntryBytes = 64L,
            purgeAsync = true,
            memoryHeadBytes = 4,
        )
        try {
            coordinator.setCurrentAudioUrl(url)
            waitUntil("stale file purged asynchronously and active spill file created") {
                !stale.exists() && coordinator.isCurrentFullyLoaded()
            }
            val activeBufs = cacheDir.listFiles().orEmpty().filter {
                it.name.startsWith("stream-") && it.name.endsWith(".buf")
            }
            assertEquals(1, activeBufs.size)
            assertTrue(activeBufs.single().exists())
        } finally {
            coordinator.shutdown()
        }
    }

    @Test
    fun mvSuppressesNextAudioPreloadUntilNonVideoPlaybackResumes() {
        val urlNext = "https://rr1---sn-a.googlevideo.com/videoplayback?id=NEXT&c=WEB_REMIX"
        val bytesNext = ByteArray(16) { (it + 7).toByte() }
        val server = MultiUrlFakeTransport(mapOf(urlNext to bytesNext))
        val cacheDir = tempFolder.newFolder("mv-suppress-cache")
        val coordinator = GooglevideoPreloadCoordinator(
            cacheDir = cacheDir,
            transportFactory = { server.createTransport() },
            chunkBytes = 8L,
            maxEntryBytes = 64L,
            retryBackoffMs = longArrayOf(0L, 0L),
        )
        try {
            // Active StreamWithVideo (MV): next audio preload MUST stay suppressed.
            coordinator.setCurrentAudioUrl(null, suppressNextPreload = true)
            coordinator.setNextAudioUrl(urlNext)
            Thread.sleep(100)
            assertEquals(0, server.openCount(urlNext))
            assertFalse(coordinator.hasNextEntry())

            // Switching to local playback clears suppression, allowing next YTM track to preload.
            coordinator.setCurrentAudioUrl(null, suppressNextPreload = false)
            coordinator.setNextAudioUrl(urlNext)
            waitUntil("next audio preloads after leaving MV") {
                coordinator.isNextFullyLoaded()
            }
            assertTrue(server.openCount(urlNext) > 0)
        } finally {
            coordinator.shutdown()
        }
    }

    @Test
    fun pumpRetriesTransientChunkBoundaryFailureAndCompletesNextPreload() {
        val urlA = "https://rr1---sn-a.googlevideo.com/videoplayback?id=RETRY&c=VISIONOS"
        val urlB = "https://rr1---sn-a.googlevideo.com/videoplayback?id=AFTER&c=VISIONOS"
        val bytesA = ByteArray(24) { (it + 1).toByte() }
        val bytesB = ByteArray(12) { (it + 40).toByte() }
        val warnings = java.util.Collections.synchronizedList(mutableListOf<String>())
        val server = MultiUrlFakeTransport(
            payloads = mapOf(urlA to bytesA, urlB to bytesB),
            failOpenOnceAt = mapOf((urlA to 8L) to RetryableFakeError("chunk 1 timeout")),
        )
        val cacheDir = tempFolder.newFolder("pump-retry-cache")
        val coordinator = GooglevideoPreloadCoordinator(
            cacheDir = cacheDir,
            transportFactory = { server.createTransport() },
            chunkBytes = 8L,
            maxEntryBytes = 64L,
            onWarning = { warnings += it },
            retryBackoffMs = longArrayOf(0L, 0L),
        )
        try {
            coordinator.setCurrentAudioUrl(urlA)
            coordinator.setNextAudioUrl(urlB)
            waitUntil("stream A recovers from chunk 1 failure and triggers stream B preload") {
                coordinator.isCurrentFullyLoaded() && coordinator.isNextFullyLoaded()
            }
            val readerA = coordinator.acquireReader(urlA)!!
            try {
                assertEquals(bytesA.size.toLong(), readerA.open(0L, C.LENGTH_UNSET.toLong()))
                assertArrayEquals(bytesA, readAll(readerA))
            } finally {
                readerA.close()
            }
            assertTrue("retry warning should be logged", warnings.any { it.contains("retry 1/2") })
        } finally {
            coordinator.shutdown()
        }
    }

    @Test
    fun pumpDoesNotRetryPermanentErrorAndReaderFallsBackCleanly() {
        val url = "https://rr1---sn-a.googlevideo.com/videoplayback?id=PERM&c=WEB_REMIX"
        val bytes = ByteArray(24) { (it + 3).toByte() }
        val warnings = java.util.Collections.synchronizedList(mutableListOf<String>())
        val server = MultiUrlFakeTransport(
            payloads = mapOf(url to bytes),
            failOpenOnceAt = mapOf((url to 8L) to NonRetryableFakeError("HTTP 403")),
        )
        val cacheDir = tempFolder.newFolder("pump-perm-cache")
        val coordinator = GooglevideoPreloadCoordinator(
            cacheDir = cacheDir,
            transportFactory = { server.createTransport() },
            chunkBytes = 8L,
            maxEntryBytes = 64L,
            onWarning = { warnings += it },
            retryBackoffMs = longArrayOf(0L, 0L),
        )
        try {
            coordinator.setCurrentAudioUrl(url)
            waitUntil("pump logs permanent failure") { warnings.any { it.contains("failed at byte 8") } }
            assertFalse(coordinator.isCurrentFullyLoaded())
            assertFalse("permanent error must not trigger retries", warnings.any { it.contains("retry") })

            // Reader serves first 8 bytes from disk, then transparently falls back for the tail.
            val reader = coordinator.acquireReader(url)!!
            try {
                assertEquals(bytes.size.toLong(), reader.open(0L, C.LENGTH_UNSET.toLong()))
                assertArrayEquals(bytes, readAll(reader))
            } finally {
                reader.close()
            }
            // Opening a second reader must NOT restart the permanently failed background pump
            // (regression guard against repeated HTTP 403 warnings on every re-open).
            val warningsBefore = warnings.size
            val opensBefore = server.openCount(url)
            val secondReader = coordinator.acquireReader(url)!!
            try {
                assertEquals(bytes.size.toLong(), secondReader.open(0L, C.LENGTH_UNSET.toLong()))
            } finally {
                secondReader.close()
            }
            Thread.sleep(100)
            assertEquals(
                "permanent pump error must not be re-triggered by subsequent opens",
                warningsBefore,
                warnings.size,
            )
            assertEquals(
                "subsequent open within buffered prefix must not issue new pump requests",
                opensBefore,
                server.openCount(url),
            )
        } finally {
            coordinator.shutdown()
        }
    }

    @Test
    fun pumpTreats416AtExactEofDuringRetryAsFullyLoaded() {
        val url = "https://rr1---sn-a.googlevideo.com/videoplayback?id=EOF416&c=WEB_REMIX"
        val bytes = ByteArray(8) { (it + 9).toByte() }
        // Omit total length on first chunk so the pump attempts to open offset 8, fails once with
        // a retryable error, and on retry receives 416 at exact EOF (position == 8).
        val server = MultiUrlFakeTransport(
            payloads = mapOf(url to bytes),
            omitTotalFor = setOf(url),
            failOpenOnceAt = mapOf((url to 8L) to RetryableFakeError("reset at eof")),
        )
        val cacheDir = tempFolder.newFolder("pump-416-cache")
        val coordinator = GooglevideoPreloadCoordinator(
            cacheDir = cacheDir,
            transportFactory = { server.createTransport() },
            chunkBytes = 8L,
            maxEntryBytes = 64L,
            retryBackoffMs = longArrayOf(0L, 0L),
        )
        try {
            coordinator.setCurrentAudioUrl(url)
            waitUntil("pump marks entry fully loaded on 416 at EOF") {
                coordinator.isCurrentFullyLoaded()
            }
            val reader = coordinator.acquireReader(url)!!
            try {
                assertEquals(bytes.size.toLong(), reader.open(0L, C.LENGTH_UNSET.toLong()))
                assertArrayEquals(bytes, readAll(reader))
            } finally {
                reader.close()
            }
        } finally {
            coordinator.shutdown()
        }
    }

    @Test
    fun setCurrentVideoUrlsPrebuffersBoundedHeadsInParallelAndSuppressesNextPreload() {
        val urlVideo = "https://rr1---sn-a.googlevideo.com/videoplayback?id=VID&c=VISIONOS"
        val urlAudio = "https://rr1---sn-a.googlevideo.com/videoplayback?id=AUD&c=VISIONOS"
        val urlNext = "https://rr1---sn-a.googlevideo.com/videoplayback?id=NEXT&c=VISIONOS"
        val videoBytes = ByteArray(40) { (it + 1).toByte() }
        val audioBytes = ByteArray(32) { (it + 50).toByte() }
        val nextBytes = ByteArray(16) { (it + 90).toByte() }
        val server = MultiUrlFakeTransport(
            payloads = mapOf(urlVideo to videoBytes, urlAudio to audioBytes, urlNext to nextBytes),
        )
        val cacheDir = tempFolder.newFolder("mv-head-cache")
        val coordinator = GooglevideoPreloadCoordinator(
            cacheDir = cacheDir,
            transportFactory = { server.createTransport() },
            chunkBytes = 8L,
            maxEntryBytes = 64L,
            videoHeadBytes = 16L,
            videoAudioHeadBytes = 8L,
            retryBackoffMs = longArrayOf(0L, 0L),
        )
        try {
            coordinator.setCurrentVideoUrls(urlVideo, urlAudio)
            coordinator.setNextAudioUrl(urlNext)
            waitUntil("video and audio head buffers start") {
                server.openCount(urlVideo) > 0 && server.openCount(urlAudio) > 0
            }
            // Next-track audio preload MUST remain suppressed while MV streams.
            Thread.sleep(100)
            assertEquals(0, server.openCount(urlNext))
            assertFalse(coordinator.hasNextEntry())

            // Both readers serve their full payloads seamlessly (head from disk, tail via fallback).
            val videoReader = coordinator.acquireReader(urlVideo)!!
            try {
                assertEquals(videoBytes.size.toLong(), videoReader.open(0L, C.LENGTH_UNSET.toLong()))
                assertArrayEquals(videoBytes, readAll(videoReader))
            } finally {
                videoReader.close()
            }
            val audioReader = coordinator.acquireReader(urlAudio)!!
            try {
                assertEquals(audioBytes.size.toLong(), audioReader.open(0L, C.LENGTH_UNSET.toLong()))
                assertArrayEquals(audioBytes, readAll(audioReader))
            } finally {
                audioReader.close()
            }

            // Switching back to non-video clears video head entries and allows next preload again.
            coordinator.setCurrentAudioUrl(null, suppressNextPreload = false)
            assertNull(coordinator.acquireReader(urlVideo))
            assertNull(coordinator.acquireReader(urlAudio))
            coordinator.setNextAudioUrl(urlNext)
            waitUntil("next audio preloads after leaving MV") { coordinator.isNextFullyLoaded() }
        } finally {
            coordinator.shutdown()
        }
    }

    @Test
    fun untrackedUrlsReturnNullReaderSoVideoStreamsBypassDiskBuffer() {
        val cacheDir = tempFolder.newFolder("bypass-cache")
        val server = MultiUrlFakeTransport(emptyMap())
        val coordinator = GooglevideoPreloadCoordinator(
            cacheDir = cacheDir,
            transportFactory = { server.createTransport() },
        )
        try {
            assertNull(coordinator.acquireReader("https://rr1.googlevideo.com/videoplayback?id=VID"))
        } finally {
            coordinator.shutdown()
        }
    }

    private fun readAll(reader: CachedGooglevideoReader): ByteArray {
        val out = ByteArrayOutputStream()
        val buf = ByteArray(7)
        while (true) {
            val n = reader.read(buf, 0, buf.size)
            if (n == C.RESULT_END_OF_INPUT) break
            assertTrue(n >= 0)
            out.write(buf, 0, n)
        }
        return out.toByteArray()
    }

    private fun waitUntil(message: String, timeoutMs: Long = 5_000L, predicate: () -> Boolean) {
        val deadline = System.currentTimeMillis() + timeoutMs
        while (System.currentTimeMillis() < deadline) {
            if (predicate()) return
            Thread.sleep(15)
        }
        assertTrue("Timed out waiting for: $message", predicate())
    }

    private class RetryableFakeError(message: String) : IOException(message)
    private class NonRetryableFakeError(message: String) : IOException(message)

    private class MultiUrlFakeTransport(
        private val payloads: Map<String, ByteArray>,
        private val gates: Map<String, Pair<CountDownLatch, CountDownLatch>> = emptyMap(),
        private val failOpenOnceAt: Map<Pair<String, Long>, IOException> = emptyMap(),
        private val omitTotalFor: Set<String> = emptySet(),
    ) {
        private val opens = ConcurrentHashMap<String, AtomicInteger>()
        private val consumedFailures = ConcurrentHashMap.newKeySet<Pair<String, Long>>()

        fun openCount(url: String): Int = opens[url]?.get() ?: 0

        fun createTransport(): GooglevideoRangeTransport = object : GooglevideoRangeTransport {
            private var activeUrl: String? = null
            private var payload: ByteArray = ByteArray(0)
            private var cursor = 0
            private var endExclusive = 0

            override fun open(
                url: String,
                position: Long,
                length: Long,
                headers: Map<String, String>,
                flags: Int,
            ): OpenedRange {
                opens.computeIfAbsent(url) { AtomicInteger(0) }.incrementAndGet()
                val failKey = url to position
                val injected = failOpenOnceAt[failKey]
                if (injected != null && consumedFailures.add(failKey)) {
                    throw injected
                }
                val data = payloads[url] ?: throw IOException("unknown URL: $url")
                if (position >= data.size) {
                    throw DataSourceException(PlaybackException.ERROR_CODE_IO_READ_POSITION_OUT_OF_RANGE)
                }
                activeUrl = url
                payload = data
                cursor = position.toInt()
                endExclusive = if (length == C.LENGTH_UNSET.toLong()) {
                    data.size
                } else {
                    minOf(data.size.toLong(), position + length).toInt()
                }
                val contentRange = if (url in omitTotalFor) {
                    "bytes $cursor-${endExclusive - 1}/*"
                } else {
                    "bytes $cursor-${endExclusive - 1}/${data.size}"
                }
                return OpenedRange(
                    responseCode = 206,
                    contentLength = (endExclusive - cursor).toLong(),
                    responseHeaders = mapOf(
                        "Content-Type" to listOf("audio/webm"),
                        "Content-Range" to listOf(contentRange),
                    ),
                )
            }

            override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
                val url = activeUrl ?: return C.RESULT_END_OF_INPUT
                gates[url]?.let { (started, release) ->
                    started.countDown()
                    try {
                        release.await(5, TimeUnit.SECONDS)
                    } catch (e: InterruptedException) {
                        Thread.currentThread().interrupt()
                        throw IOException("interrupted", e)
                    }
                }
                if (cursor >= endExclusive) return C.RESULT_END_OF_INPUT
                val n = minOf(length, endExclusive - cursor)
                System.arraycopy(payload, cursor, buffer, offset, n)
                cursor += n
                return n
            }

            override fun close() {
                activeUrl = null
            }

            override fun isRetryableReadError(error: IOException): Boolean =
                error is RetryableFakeError

            override fun isOutOfRangeError(error: IOException): Boolean =
                error is DataSourceException &&
                    error.reason == PlaybackException.ERROR_CODE_IO_READ_POSITION_OUT_OF_RANGE
        }
    }
}
