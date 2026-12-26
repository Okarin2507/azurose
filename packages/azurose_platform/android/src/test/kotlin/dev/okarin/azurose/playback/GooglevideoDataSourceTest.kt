package dev.okarin.azurose.playback

import android.net.JvmTestUri
import androidx.media3.common.C
import androidx.media3.common.PlaybackException
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSourceException
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.HttpDataSource
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.BufferedReader
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStreamReader
import java.io.InterruptedIOException
import java.net.InetAddress
import java.net.ServerSocket
import java.net.SocketTimeoutException
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicReference

@UnstableApi
class GooglevideoDataSourceTest {

    @Test
    fun retryableGooglevideoErrorAllowsTimeoutsAnd5xxButRejects4xxAndInterrupts() {
        val spec = DataSpec.Builder()
            .setUri(JvmTestUri.parse("https://rr1.googlevideo.com/videoplayback"))
            .build()

        // SocketTimeoutException extends InterruptedIOException in Java: must STILL be retryable.
        val readTimeout = HttpDataSource.HttpDataSourceException(
            SocketTimeoutException("read timed out"),
            spec,
            PlaybackException.ERROR_CODE_IO_NETWORK_CONNECTION_TIMEOUT,
            HttpDataSource.HttpDataSourceException.TYPE_READ,
        )
        assertTrue(isRetryableGooglevideoError(readTimeout, threadInterrupted = false))

        // Generic transport IO wrapped in HttpDataSourceException is retryable unless interrupted.
        val networkReset = HttpDataSource.HttpDataSourceException(
            IOException("connection reset"),
            spec,
            PlaybackException.ERROR_CODE_IO_NETWORK_CONNECTION_FAILED,
            HttpDataSource.HttpDataSourceException.TYPE_READ,
        )
        assertTrue(isRetryableGooglevideoError(networkReset, threadInterrupted = false))
        assertFalse(isRetryableGooglevideoError(networkReset, threadInterrupted = true))

        // Real cancellation interrupts (non-timeout InterruptedIOException) are NOT retryable.
        val cancelledIo = HttpDataSource.HttpDataSourceException(
            InterruptedIOException("cancelled"),
            spec,
            PlaybackException.ERROR_CODE_IO_UNSPECIFIED,
            HttpDataSource.HttpDataSourceException.TYPE_READ,
        )
        assertFalse(isRetryableGooglevideoError(cancelledIo, threadInterrupted = false))
        assertFalse(isRetryableGooglevideoError(InterruptedIOException("cancelled"), threadInterrupted = false))

        // Permanent 4xx HTTP rejections must NOT be retried; 429 and 5xx ARE retryable.
        fun statusErr(code: Int) = HttpDataSource.InvalidResponseCodeException(
            code,
            null,
            null,
            emptyMap(),
            spec,
            ByteArray(0),
        )
        assertFalse(isRetryableGooglevideoError(statusErr(403), threadInterrupted = false))
        assertFalse(isRetryableGooglevideoError(statusErr(404), threadInterrupted = false))
        assertFalse(isRetryableGooglevideoError(statusErr(410), threadInterrupted = false))
        assertFalse(isRetryableGooglevideoError(statusErr(416), threadInterrupted = false))
        assertTrue(isRetryableGooglevideoError(statusErr(429), threadInterrupted = false))
        assertTrue(isRetryableGooglevideoError(statusErr(500), threadInterrupted = false))
        assertTrue(isRetryableGooglevideoError(statusErr(503), threadInterrupted = false))
    }

    @Test
    fun googlevideoHostValidationMatchesHttpsSubdomainsAndRejectsSpoofing() {
        assertTrue(isGooglevideoHttpsUrl("https://googlevideo.com/videoplayback"))
        assertTrue(isGooglevideoHttpsUrl("https://rr1---sn-abc.googlevideo.com/videoplayback?c=WEB_REMIX"))
        assertTrue(isGooglevideoHttpsUrl("https://RR2.GOOGLEVIDEO.COM:443/videoplayback"))

        assertFalse(isGooglevideoHttpsUrl("http://rr1.googlevideo.com/videoplayback"))
        assertFalse(isGooglevideoHttpsUrl("https://googlevideo.com.evil.com/videoplayback"))
        assertFalse(isGooglevideoHttpsUrl("https://evilgooglevideo.com/videoplayback"))
        assertFalse(isGooglevideoHttpsUrl("https://user@rr1.googlevideo.com/videoplayback"))
        assertFalse(isGooglevideoHttpsUrl("https://rr1.googlevideo.com:notaport/videoplayback"))
        assertFalse(isGooglevideoHttpsUrl("https://rr1.googlevideo.com/video playback"))
        assertFalse(isGooglevideoHttpsUrl("file:///storage/emulated/0/song.flac"))
        assertFalse(isGooglevideoHttpsUrl("content://media/external/audio/media/42"))
    }

    @Test
    fun headersMatchClientEncodedInGooglevideoQuery() {
        val remix = headersForGooglevideoUrl("https://rr1.googlevideo.com/videoplayback?itag=251&c=WEB_REMIX&n=abc#frag")
        assertEquals(GooglevideoDataSource.WEB_USER_AGENT, remix["User-Agent"])
        assertEquals(GooglevideoDataSource.MUSIC_ORIGIN, remix["Origin"])
        assertEquals(GooglevideoDataSource.MUSIC_REFERER, remix["Referer"])

        val web = headersForGooglevideoUrl("https://rr1.googlevideo.com/videoplayback?c=web")
        assertEquals(GooglevideoDataSource.WEB_USER_AGENT, web["User-Agent"])
        assertEquals(GooglevideoDataSource.MUSIC_ORIGIN, web["Origin"])
        assertEquals(GooglevideoDataSource.MUSIC_REFERER, web["Referer"])

        val visionOs = headersForGooglevideoUrl("https://rr1.googlevideo.com/videoplayback?c=VISIONOS&itag=251")
        assertEquals(GooglevideoDataSource.VISIONOS_USER_AGENT, visionOs["User-Agent"])
        assertNull(visionOs["Origin"])
        assertNull(visionOs["Referer"])

        val fallback = headersForGooglevideoUrl("https://rr1.googlevideo.com/videoplayback?itag=251")
        assertEquals(GooglevideoDataSource.DEFAULT_YTM_USER_AGENT, fallback["User-Agent"])
        assertNull(fallback["Origin"])
        assertNull(fallback["Referer"])

        val merged = mergeGooglevideoHeaders(
            url = "https://rr1.googlevideo.com/videoplayback?c=WEB_REMIX",
            callerHeaders = mapOf(
                "user-agent" to "AndroidXMedia3/1.11.1",
                "ORIGIN" to "https://wrong.example",
                "Referer" to "https://wrong.example/",
                "Range" to "bytes=0-10",
                "Accept-Encoding" to "identity",
            ),
        )
        assertEquals(GooglevideoDataSource.WEB_USER_AGENT, merged["User-Agent"])
        assertEquals(GooglevideoDataSource.MUSIC_ORIGIN, merged["Origin"])
        assertEquals(GooglevideoDataSource.MUSIC_REFERER, merged["Referer"])
        assertEquals("identity", merged["Accept-Encoding"])
        assertFalse(merged.keys.any { it.equals("Range", ignoreCase = true) })
    }

    @Test
    fun parseContentRangeTotalParsesValidHeadersAndRejectsMalformedOnes() {
        assertEquals(
            3456789L,
            parseContentRangeTotal(mapOf("Content-Range" to listOf("bytes 0-1048575/3456789"))),
        )
        assertEquals(
            10L,
            parseContentRangeTotal(mapOf("content-range" to listOf("BYTES 0-9/10"))),
        )
        assertNull(parseContentRangeTotal(mapOf("Content-Range" to listOf("bytes 0-9/*"))))
        assertNull(parseContentRangeTotal(mapOf("Content-Range" to listOf("bytes */10"))))
        assertNull(parseContentRangeTotal(mapOf("Content-Range" to listOf("bytes 10-5/20"))))
        assertNull(parseContentRangeTotal(mapOf("Content-Range" to listOf("bytes 0-10/10"))))
        assertNull(parseContentRangeTotal(emptyMap()))
    }

    @Test
    fun factoryHttpDataSourcePreservesPerRequestUserAgentOverWire() {
        val factory = GooglevideoDataSource.Factory()
        val remixHeaders = captureWireHeaders(
            factory = factory,
            requestHeaders = headersForGooglevideoUrl("https://rr1.googlevideo.com/videoplayback?c=WEB_REMIX"),
            position = 0L,
            length = 4L,
        )
        assertEquals(GooglevideoDataSource.WEB_USER_AGENT, remixHeaders["user-agent"])
        // Desktop OpenJDK's HttpURLConnection strips `Origin` unless `sun.net.http.allowRestrictedHeaders`
        // is set before class init (Android's OkHttp-backed HttpURLConnection sends it verbatim).
        remixHeaders["origin"]?.let { assertEquals(GooglevideoDataSource.MUSIC_ORIGIN, it) }
        assertEquals(GooglevideoDataSource.MUSIC_REFERER, remixHeaders["referer"])
        assertEquals("bytes=0-3", remixHeaders["range"])

        val visionOsHeaders = captureWireHeaders(
            factory = factory,
            requestHeaders = headersForGooglevideoUrl("https://rr1.googlevideo.com/videoplayback?c=VISIONOS"),
            position = 4L,
            length = 4L,
        )
        assertEquals(GooglevideoDataSource.VISIONOS_USER_AGENT, visionOsHeaders["user-agent"])
        assertNull(visionOsHeaders["origin"])
        assertNull(visionOsHeaders["referer"])
        assertEquals("bytes=4-7", visionOsHeaders["range"])
    }

    @Test
    fun chunkStreamReadsAcrossMultipleRangeChunksAndPreservesHeaders() {
        val payload = ByteArray(10) { (it + 1).toByte() }
        val transport = FakeRangeTransport(payload)
        val stream = GooglevideoChunkStream(transport, chunkBytes = 4L)
        val url = "https://rr1.googlevideo.com/videoplayback?itag=251&c=WEB_REMIX"

        val total = stream.open(url, position = 0L, length = C.LENGTH_UNSET.toLong())
        assertEquals(10L, total)
        assertEquals(listOf("audio/webm"), stream.responseHeaders["Content-Type"])

        val actual = readAll(stream, bufferSize = 3)
        assertArrayEquals(payload, actual)
        assertEquals(
            listOf(0L to 4L, 4L to 4L, 8L to 2L),
            transport.requests.map { it.position to it.length },
        )
        assertTrue(transport.requests.all { it.headers["User-Agent"] == GooglevideoDataSource.WEB_USER_AGENT })
        assertTrue(transport.requests.all { it.headers["Origin"] == GooglevideoDataSource.MUSIC_ORIGIN })
        assertEquals(0, transport.openCount)
        stream.close()
        assertTrue(stream.responseHeaders.isEmpty())
    }

    @Test
    fun chunkStreamHonorsSeekOffsetAndCallerLength() {
        val payload = ByteArray(10) { (it + 10).toByte() }
        val transport = FakeRangeTransport(payload)
        val stream = GooglevideoChunkStream(transport, chunkBytes = 4L)

        val total = stream.open(
            url = "https://rr1.googlevideo.com/videoplayback?c=VISIONOS",
            position = 3L,
            length = 5L,
        )
        assertEquals(5L, total)
        val actual = readAll(stream, bufferSize = 8)
        assertArrayEquals(payload.copyOfRange(3, 8), actual)
        assertEquals(listOf(3L to 4L, 7L to 1L), transport.requests.map { it.position to it.length })
        stream.close()
    }

    @Test
    fun chunkStreamReopensUnboundedOn200OkSoBodyIsNotTruncatedAtChunkSize() {
        val payload = ByteArray(10) { (it + 20).toByte() }
        val transport = FakeRangeTransport(payload, ignoreRangeWith200 = true)
        val stream = GooglevideoChunkStream(transport, chunkBytes = 4L)

        val total = stream.open(
            url = "https://rr1.googlevideo.com/videoplayback?c=VISIONOS",
            position = 0L,
            length = C.LENGTH_UNSET.toLong(),
        )
        assertEquals(10L, total)
        val actual = readAll(stream, bufferSize = 3)
        assertArrayEquals(payload, actual)
        // First request asked for 4 bytes, server ignored Range with 200 OK; stream reopened
        // with LENGTH_UNSET so DefaultHttpDataSource does not cap bytesToRead at 4.
        assertEquals(
            listOf(0L to 4L, 0L to C.LENGTH_UNSET.toLong()),
            transport.requests.map { it.position to it.length },
        )
        assertEquals(0, transport.openCount)
        stream.close()
    }

    @Test
    fun chunkStreamReopensOnceOnRetryableMidChunkDrop() {
        val payload = ByteArray(10) { (it + 30).toByte() }
        val transport = FakeRangeTransport(payload, failReadOnceAtByte = 5)
        val stream = GooglevideoChunkStream(transport, chunkBytes = 4L)

        stream.open(
            url = "https://rr1.googlevideo.com/videoplayback?c=WEB_REMIX",
            position = 0L,
            length = C.LENGTH_UNSET.toLong(),
        )
        val actual = readAll(stream, bufferSize = 2)
        assertArrayEquals(payload, actual)
        // Chunk 1: 0..4, chunk 2: 4..8 (reads 1 byte, drops at 5), retry chunk: 5..9, tail: 9..10.
        assertEquals(
            listOf(0L to 4L, 4L to 4L, 5L to 4L, 9L to 1L),
            transport.requests.map { it.position to it.length },
        )
        stream.close()
    }

    @Test
    fun chunkStreamMidChunkRetryTreats416AtEofOnUnknownLengthStreamAsEof() {
        val payload = ByteArray(4) { (it + 50).toByte() }
        val transport = FakeRangeTransport(
            payload,
            omitTotalInContentRange = true,
            failReadOnceAtByte = 4,
            reportUnsetChunkLength = true,
        )
        val stream = GooglevideoChunkStream(transport, chunkBytes = 4L)

        stream.open(
            url = "https://rr1.googlevideo.com/videoplayback?c=WEB_REMIX",
            position = 0L,
            length = C.LENGTH_UNSET.toLong(),
        )
        val actual = readAll(stream, bufferSize = 4)
        assertArrayEquals(payload, actual)
        assertEquals(2, transport.requests.size)
        stream.close()
    }

    @Test
    fun chunkStreamDoesNotRetryNonRetryableReadError() {
        val payload = ByteArray(10) { it.toByte() }
        val transport = FakeRangeTransport(
            payload,
            failReadOnceAtByte = 2,
            retryableReadError = false,
        )
        val stream = GooglevideoChunkStream(transport, chunkBytes = 4L)
        stream.open(
            url = "https://rr1.googlevideo.com/videoplayback?c=WEB_REMIX",
            position = 0L,
            length = C.LENGTH_UNSET.toLong(),
        )
        try {
            readAll(stream, bufferSize = 2)
            fail("expected non-retryable IOException")
        } catch (_: IOException) {
            // Expected.
        } finally {
            stream.close()
        }
        assertEquals(1, transport.requests.size)
    }

    @Test
    fun chunkStreamTreats416OnSubsequentChunkOfUnknownLengthStreamAsEof() {
        val payload = ByteArray(8) { (it + 40).toByte() }
        val transport = FakeRangeTransport(payload, omitTotalInContentRange = true)
        val stream = GooglevideoChunkStream(transport, chunkBytes = 4L)

        val total = stream.open(
            url = "https://rr1.googlevideo.com/videoplayback?c=WEB_REMIX",
            position = 0L,
            length = C.LENGTH_UNSET.toLong(),
        )
        assertEquals(C.LENGTH_UNSET.toLong(), total)
        val actual = readAll(stream, bufferSize = 4)
        assertArrayEquals(payload, actual)
        // Requests: 0..4, 4..8, then 8..12 receives 416 -> EOF.
        assertEquals(3, transport.requests.size)
        stream.close()
    }

    @Test
    fun chunkStreamTreatsNonThrowing416AtExactEofWithOversizedCallerLengthAsEof() {
        val payload = ByteArray(8) { (it + 60).toByte() }
        val transport = FakeRangeTransport(
            payload,
            omitTotalInContentRange = true,
            returnNonThrowing416AtExactEof = true,
        )
        val stream = GooglevideoChunkStream(transport, chunkBytes = 4L)

        // Caller asked for 12 bytes, but the server only has 8 and answers chunk 3 (offset 8)
        // with Media3's non-throwing 416 `bytes */8`.
        stream.open(
            url = "https://rr1.googlevideo.com/videoplayback?c=WEB_REMIX",
            position = 0L,
            length = 12L,
        )
        val actual = readAll(stream, bufferSize = 4)
        assertArrayEquals(payload, actual)
        // Exactly 3 requests (0..4, 4..8, 8..12 -> 416 EOF), no empty-chunk retry loop.
        assertEquals(3, transport.requests.size)
        assertEquals(0, transport.openCount)
        stream.close()
    }

    @Test
    fun chunkStreamPropagates416OnInitialOpen() {
        val payload = ByteArray(4) { it.toByte() }
        val transport = FakeRangeTransport(payload)
        val stream = GooglevideoChunkStream(transport, chunkBytes = 4L)
        try {
            stream.open(
                url = "https://rr1.googlevideo.com/videoplayback?c=WEB_REMIX",
                position = 10L,
                length = C.LENGTH_UNSET.toLong(),
            )
            fail("expected 416 out-of-range error")
        } catch (e: DataSourceException) {
            assertEquals(PlaybackException.ERROR_CODE_IO_READ_POSITION_OUT_OF_RANGE, e.reason)
        }
        assertEquals(0, transport.openCount)
    }

    @Test
    fun chunkStreamFailsAfterConsecutiveEmptyChunksWhenBytesOwed() {
        val payload = ByteArray(8) { it.toByte() }
        val transport = FakeRangeTransport(payload, forceEmptyReadsAfterByte = 2)
        val stream = GooglevideoChunkStream(transport, chunkBytes = 4L)
        stream.open(
            url = "https://rr1.googlevideo.com/videoplayback?c=WEB_REMIX",
            position = 0L,
            length = C.LENGTH_UNSET.toLong(),
        )
        try {
            readAll(stream, bufferSize = 2)
            fail("expected DataSourceException on repeated empty chunks")
        } catch (e: DataSourceException) {
            assertEquals(PlaybackException.ERROR_CODE_IO_UNSPECIFIED, e.reason)
        } finally {
            stream.close()
        }
    }

    @Test
    fun chunkStreamHandlesZeroLengthAndRejectsNegativePosition() {
        val transport = FakeRangeTransport(ByteArray(4))
        val stream = GooglevideoChunkStream(transport, chunkBytes = 4L)
        assertEquals(
            0L,
            stream.open("https://rr1.googlevideo.com/videoplayback", position = 0L, length = 0L),
        )
        assertEquals(C.RESULT_END_OF_INPUT, stream.read(ByteArray(4), 0, 4))
        assertTrue(transport.requests.isEmpty())
        stream.close()

        try {
            stream.open("https://rr1.googlevideo.com/videoplayback", position = -1L, length = 4L)
            fail("expected negative position rejection")
        } catch (e: DataSourceException) {
            assertEquals(PlaybackException.ERROR_CODE_IO_READ_POSITION_OUT_OF_RANGE, e.reason)
        }
    }

    private fun captureWireHeaders(
        factory: GooglevideoDataSource.Factory,
        requestHeaders: Map<String, String>,
        position: Long,
        length: Long,
    ): Map<String, String> {
        val captured = AtomicReference<Map<String, String>>(emptyMap())
        val done = CountDownLatch(1)
        ServerSocket(0, 1, InetAddress.getLoopbackAddress()).use { server ->
            val thread = Thread {
                try {
                    server.accept().use { socket ->
                        val reader = BufferedReader(InputStreamReader(socket.getInputStream(), Charsets.ISO_8859_1))
                        reader.readLine() // request line
                        val headers = LinkedHashMap<String, String>()
                        while (true) {
                            val line = reader.readLine() ?: break
                            if (line.isEmpty()) break
                            val colon = line.indexOf(':')
                            if (colon > 0) {
                                headers[line.substring(0, colon).trim().lowercase()] =
                                    line.substring(colon + 1).trim()
                            }
                        }
                        captured.set(headers)
                        val body = ByteArray(length.toInt()) { 0x42 }
                        val endByte = position + length - 1
                        val resp = buildString {
                            append("HTTP/1.1 206 Partial Content\r\n")
                            append("Content-Type: audio/webm\r\n")
                            append("Content-Range: bytes $position-$endByte/${position + length + 10}\r\n")
                            append("Content-Length: ${body.size}\r\n")
                            append("Connection: close\r\n\r\n")
                        }
                        socket.getOutputStream().write(resp.toByteArray(Charsets.ISO_8859_1))
                        socket.getOutputStream().write(body)
                        socket.getOutputStream().flush()
                    }
                } finally {
                    done.countDown()
                }
            }
            thread.start()
            val http = factory.createHttpDataSource()
            val spec = DataSpec.Builder()
                .setUri(JvmTestUri("http://127.0.0.1:${server.localPort}/videoplayback"))
                .setPosition(position)
                .setLength(length)
                .setHttpRequestHeaders(requestHeaders)
                .build()
            try {
                http.open(spec)
                val buf = ByteArray(length.toInt())
                assertEquals(length.toInt(), http.read(buf, 0, buf.size))
            } finally {
                http.close()
            }
            assertTrue("loopback server did not finish", done.await(5, TimeUnit.SECONDS))
        }
        return captured.get()
    }

    private fun readAll(stream: GooglevideoChunkStream, bufferSize: Int): ByteArray {
        val out = ByteArrayOutputStream()
        val buf = ByteArray(bufferSize)
        while (true) {
            val n = stream.read(buf, 0, buf.size)
            if (n == C.RESULT_END_OF_INPUT) break
            out.write(buf, 0, n)
        }
        return out.toByteArray()
    }

    private data class RecordedRequest(
        val url: String,
        val position: Long,
        val length: Long,
        val headers: Map<String, String>,
        val flags: Int,
    )

    private class FakeRangeTransport(
        private val payload: ByteArray,
        private val ignoreRangeWith200: Boolean = false,
        private val omitTotalInContentRange: Boolean = false,
        private val failReadOnceAtByte: Int? = null,
        private val retryableReadError: Boolean = true,
        private val forceEmptyReadsAfterByte: Int? = null,
        private val returnNonThrowing416AtExactEof: Boolean = false,
        private val reportUnsetChunkLength: Boolean = false,
    ) : GooglevideoRangeTransport {
        val requests = mutableListOf<RecordedRequest>()
        var openCount = 0
            private set

        private var cursor = 0
        private var chunkEnd = 0
        private var failedOnce = false

        override fun open(
            url: String,
            position: Long,
            length: Long,
            headers: Map<String, String>,
            flags: Int,
        ): OpenedRange {
            requests += RecordedRequest(url, position, length, headers, flags)
            if (position == payload.size.toLong() && returnNonThrowing416AtExactEof) {
                openCount++
                cursor = payload.size
                chunkEnd = payload.size
                return OpenedRange(
                    responseCode = 416,
                    contentLength = length,
                    responseHeaders = mapOf("Content-Range" to listOf("bytes */${payload.size}")),
                )
            }
            if (position >= payload.size) {
                throw DataSourceException(PlaybackException.ERROR_CODE_IO_READ_POSITION_OUT_OF_RANGE)
            }
            openCount++
            cursor = position.toInt()
            if (ignoreRangeWith200) {
                // Mirror Media3 DefaultHttpDataSource: a finite dataSpec.length caps bytesToRead
                // even on a 200 OK full-body response.
                val remaining = (payload.size - cursor).toLong()
                val served = if (length == C.LENGTH_UNSET.toLong()) remaining else minOf(length, remaining)
                chunkEnd = cursor + served.toInt()
                return OpenedRange(
                    responseCode = 200,
                    contentLength = served,
                    responseHeaders = mapOf("Content-Type" to listOf("audio/webm")),
                )
            }
            val endExclusive = if (length == C.LENGTH_UNSET.toLong()) {
                payload.size
            } else {
                minOf(payload.size.toLong(), position + length).toInt()
            }
            chunkEnd = endExclusive
            val totalPart = if (omitTotalInContentRange) "*" else payload.size.toString()
            return OpenedRange(
                responseCode = 206,
                contentLength = if (reportUnsetChunkLength) {
                    C.LENGTH_UNSET.toLong()
                } else {
                    (endExclusive - cursor).toLong()
                },
                responseHeaders = mapOf(
                    "Content-Type" to listOf("audio/webm"),
                    "Content-Range" to listOf("bytes $cursor-${endExclusive - 1}/$totalPart"),
                ),
            )
        }

        override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
            if (forceEmptyReadsAfterByte != null && cursor >= forceEmptyReadsAfterByte) {
                return C.RESULT_END_OF_INPUT
            }
            if (failReadOnceAtByte != null && !failedOnce && cursor >= failReadOnceAtByte) {
                failedOnce = true
                throw SimulatedReadError(retryableReadError)
            }
            if (cursor >= chunkEnd) return C.RESULT_END_OF_INPUT
            val stopAt = listOfNotNull(
                chunkEnd,
                failReadOnceAtByte?.takeIf { !failedOnce && it > cursor },
                forceEmptyReadsAfterByte?.takeIf { it > cursor },
            ).min()
            val count = minOf(length, stopAt - cursor)
            System.arraycopy(payload, cursor, buffer, offset, count)
            cursor += count
            return count
        }

        override fun close() {
            if (openCount > 0) openCount--
        }

        override fun isRetryableReadError(error: IOException): Boolean =
            error is SimulatedReadError && error.retryable

        override fun isOutOfRangeError(error: IOException): Boolean =
            error is DataSourceException &&
                error.reason == PlaybackException.ERROR_CODE_IO_READ_POSITION_OUT_OF_RANGE
    }

    private class SimulatedReadError(val retryable: Boolean) : IOException("simulated read failure")
}
