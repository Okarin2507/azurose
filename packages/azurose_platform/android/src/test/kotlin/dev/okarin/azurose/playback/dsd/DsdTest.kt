package dev.okarin.azurose.playback.dsd

import androidx.media3.common.Format
import androidx.media3.common.MimeTypes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** DSD format metadata shared by the extractors, the DSD renderer and the USB sink. */
class DsdTest {

    @Test
    fun dsdRatesAreRecognisedAtAndAboveOneMegahertz() {
        assertFalse(Dsd.isDsdRate(-1))
        assertFalse(Dsd.isDsdRate(0))
        assertFalse(Dsd.isDsdRate(44_100))
        assertFalse(Dsd.isDsdRate(999_999))
        assertTrue(Dsd.isDsdRate(1_000_000))
        assertTrue(Dsd.isDsdRate(2_822_400))
        assertTrue(Dsd.isDsdRate(5_644_800))
        assertTrue(Dsd.isDsdRate(11_289_600))
    }

    @Test
    fun labelsDistinguishThe44kAnd48kFamilies() {
        assertEquals("DSD64", Dsd.label(2_822_400))
        assertEquals("DSD128", Dsd.label(5_644_800))
        assertEquals("DSD256", Dsd.label(11_289_600))
        // 48 kHz family DSD64/128 (3.072 / 6.144 MHz).
        assertEquals("DSD64", Dsd.label(3_072_000))
        assertEquals("DSD128", Dsd.label(6_144_000))
        assertEquals("DSD", Dsd.label(0))
        assertEquals("DSD", Dsd.label(-1))
        assertEquals("DSD", Dsd.label(1_000_000))
    }

    @Test
    fun onlyTheAzuroseDsdMimeIsTreatedAsDsd() {
        assertTrue(Dsd.isDsd(Format.Builder().setSampleMimeType(Dsd.MIME).build()))
        assertFalse(Dsd.isDsd(Format.Builder().setSampleMimeType(MimeTypes.AUDIO_RAW).build()))
        assertFalse(Dsd.isDsd(Format.Builder().setSampleMimeType(MimeTypes.AUDIO_FLAC).build()))
        assertFalse(Dsd.isDsd(null))
    }

    @Test
    fun dsdSilenceByteIsTheBalancedIdlePattern() {
        // 0x69 = 0110_1001 gives equal 1/0 density; all-zero DSD is full-scale DC (dangerous).
        assertEquals(0x69.toByte(), Dsd.SILENCE_BYTE)
        assertEquals(4, Dsd.FRAME_ALIGN)
    }
}
