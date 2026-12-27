package dev.okarin.azurose.data.library

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.azurose_bridge.TrackDetailU

/** WP6.4: the pure seams of the MediaCodec R128 scan (decode itself needs a device). */
class ReplayGainScannerTest {

    private fun track(key: String, album: String, filePath: String = key) = TrackDetailU(
        key = key,
        title = key,
        artist = "artist",
        album = album,
        durationS = 180.0,
        filePath = filePath,
        playUri = "file://$filePath",
        trackNumber = 1,
        discNumber = 1,
        codec = "FLAC",
        quality = "",
        sampleRate = 44_100,
        bitsPerSample = 16,
        channels = 2,
        thumbPath = null,
        fullPath = null,
        replayGainTrackDb = null,
        replayGainTrackPeak = null,
        replayGainAlbumDb = null,
        replayGainAlbumPeak = null,
    )

    @Test
    fun dsdFilesAreSkippedUpFront() {
        assertTrue(ReplayGainScanner.isDsdFile("/music/a.dsf"))
        assertTrue(ReplayGainScanner.isDsdFile("/music/a.DFF"))
        assertTrue(ReplayGainScanner.isDsdFile("/saf/primary:Music/a.dsf"))
        assertFalse(ReplayGainScanner.isDsdFile("/music/a.flac"))
        assertFalse(ReplayGainScanner.isDsdFile("/music.dsf/a.flac"))
    }

    @Test
    fun supportedPcmEncodingsMatchTheAnalyzerInputs() {
        // android.media.AudioFormat constants (16-bit, float, 24-bit packed, 32-bit).
        assertTrue(ReplayGainScanner.isSupportedPcmEncoding(2)) // ENCODING_PCM_16BIT
        assertTrue(ReplayGainScanner.isSupportedPcmEncoding(4)) // ENCODING_PCM_FLOAT
        assertTrue(ReplayGainScanner.isSupportedPcmEncoding(21)) // 24-bit packed
        assertTrue(ReplayGainScanner.isSupportedPcmEncoding(22)) // 32-bit
        assertFalse(ReplayGainScanner.isSupportedPcmEncoding(0))
        assertFalse(ReplayGainScanner.isSupportedPcmEncoding(3)) // 8-bit: not fed
    }

    @Test
    fun alignedBatchBytesDividesEveryFrameSize() {
        for (encoding in ReplayGainScanner.SUPPORTED_PCM_ENCODINGS) {
            val bps = ReplayGainScanner.bytesPerSample(encoding)
            for (channels in 1..8) {
                val frame = bps * channels
                val size = ReplayGainScanner.alignedBatchBytes(encoding, channels)
                assertTrue("encoding=$encoding ch=$channels size=$size", size > 0)
                assertTrue("size <= PCM_BATCH_BYTES", size <= ReplayGainScanner.PCM_BATCH_BYTES)
                assertEquals("aligned to frame=$frame", 0, size % frame)
            }
        }
    }

    @Test
    fun unknownAlbumTracksAreTrackOnlySingleBatches() {
        val batches = ReplayGainScanner.measureBatches(
            listOf(
                track("a1", "A"),
                track("u1", ReplayGainScanner.UNKNOWN_ALBUM),
                track("a2", "A"),
                track("u2", ReplayGainScanner.UNKNOWN_ALBUM),
            ),
        )
        assertEquals(
            listOf(true to listOf("a1", "a2"), false to listOf("u1"), false to listOf("u2")),
            batches.map { (mode, group) -> mode to group.map { it.key } },
        )
    }

    @Test
    fun groupingKeepsFirstSeenAlbumOrder() {
        val groups = ReplayGainScanner.groupByAlbum(
            listOf(
                track("b1", "B"),
                track("a1", "A"),
                track("b2", "B"),
                track("c1", "C"),
                track("a2", "A"),
            ),
        )
        assertEquals(listOf("B", "A", "C"), groups.map { it.first().album })
        assertEquals(listOf("b1", "b2"), groups[0].map { it.key })
        assertEquals(listOf("a1", "a2"), groups[1].map { it.key })
    }
}
