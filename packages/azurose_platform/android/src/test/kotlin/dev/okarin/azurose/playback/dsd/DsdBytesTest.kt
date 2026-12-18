package dev.okarin.azurose.playback.dsd

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Pure helpers from the DSD extractors (no fakes, no Android). */
class DsdBytesTest {

    @Test
    fun reverseTableMirrorsBits() {
        assertEquals(0x80.toByte(), DsdBytes.REVERSE[0x01])
        assertEquals(0x01.toByte(), DsdBytes.REVERSE[0x80.toInt()])
        assertEquals(0xFF.toByte(), DsdBytes.REVERSE[0xFF])
        assertEquals(0.toByte(), DsdBytes.REVERSE[0])
        // 0b1011_0001 mirrored is 0b1000_1101.
        assertEquals(0x8D.toByte(), DsdBytes.REVERSE[0xB1])
    }

    @Test
    fun alignRoundsUpToFrameBoundary() {
        val align = Dsd.FRAME_ALIGN
        assertEquals(0, DsdBytes.alignFrames(0))
        assertEquals(align, DsdBytes.alignFrames(1))
        assertEquals(align, DsdBytes.alignFrames(align))
        assertEquals(2 * align, DsdBytes.alignFrames(align + 1))
    }

    @Test
    fun frameTimeConversionIsMonotonicAndBackWithinOneFrame() {
        val rate = 2_822_400 // DSD64
        // One byte frame = 8 DSD samples; at DSD64 that is 8/2.8224MHz s.
        assertEquals(2L, DsdBytes.frameTimeUs(1, rate)) // 8_000_000/2_822_400 = 2.83 -> 2
        var previousUs = -1L
        for (frame in listOf(0L, 1L, 100L, 123_456L, 10_000_000L)) {
            val us = DsdBytes.frameTimeUs(frame, rate)
            assertEquals(frame * 8_000_000L / rate, us)
            assertTrue("frame times increase", us > previousUs)
            previousUs = us
            // Integer truncation loses under one frame on the way back (never more).
            val back = DsdBytes.timeToFrame(us, rate)
            assertTrue("back-conversion within one frame (frame=$frame back=$back)", frame - back in 0..1)
        }
    }

    @Test
    fun interleaveMsbFirstStereo() {
        val dst = ByteArray(64)
        val written = DsdBytes.interleaveBlockGroup(
            src = byteArrayOf(0x11, 0x22, 0x33, 0x44),
            blockSize = 2,
            channels = 2,
            validBytes = 2,
            lsbFirst = false,
            dst = dst,
        )
        val frames = DsdBytes.alignFrames(2)
        assertEquals(frames * 2, written)
        assertArrayEquals(byteArrayOf(0x11, 0x33, 0x22, 0x44), dst.copyOfRange(0, 4))
        assertEquals(Dsd.SILENCE_BYTE, dst[4])
    }

    @Test
    fun interleaveLsbFirstReversesBits() {
        val dst = ByteArray(64)
        DsdBytes.interleaveBlockGroup(
            src = byteArrayOf(0x01),
            blockSize = 1,
            channels = 1,
            validBytes = 1,
            lsbFirst = true,
            dst = dst,
        )
        assertEquals(0x80.toByte(), dst[0])
    }
}
