package dev.okarin.azurose.playback.usb

import androidx.media3.common.C
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.azurose_bridge.UsbPcmEncoding

/** Pure format/rate negotiation helpers of the USB direct AudioSink (no native driver needed). */
class UsbDirectAudioSinkTest {

    @Test
    fun media3PcmEncodingsMapToTheDriverLayouts() {
        assertEquals(UsbPcmEncoding.PCM16_LE, toUsbPcmEncoding(C.ENCODING_PCM_16BIT))
        assertEquals(UsbPcmEncoding.PCM24_LE, toUsbPcmEncoding(C.ENCODING_PCM_24BIT))
        assertEquals(UsbPcmEncoding.PCM24_BE, toUsbPcmEncoding(C.ENCODING_PCM_24BIT_BIG_ENDIAN))
        assertEquals(UsbPcmEncoding.PCM32_LE, toUsbPcmEncoding(C.ENCODING_PCM_32BIT))
        assertEquals(UsbPcmEncoding.PCM32_BE, toUsbPcmEncoding(C.ENCODING_PCM_32BIT_BIG_ENDIAN))
        assertEquals(UsbPcmEncoding.PCM_FLOAT32_LE, toUsbPcmEncoding(C.ENCODING_PCM_FLOAT))
    }

    @Test
    fun unsupportedMedia3EncodingsAreRejected() {
        assertNull(toUsbPcmEncoding(C.ENCODING_PCM_8BIT))
        assertNull(toUsbPcmEncoding(C.ENCODING_PCM_16BIT_BIG_ENDIAN))
        assertNull(toUsbPcmEncoding(C.ENCODING_PCM_FLOAT_BIG_ENDIAN))
        assertNull(toUsbPcmEncoding(C.ENCODING_INVALID))
    }

    @Test
    fun integerEncodingsDictateTheirOwnSourceBits() {
        assertEquals(16, resolveSourceBits(C.ENCODING_PCM_16BIT, 24))
        assertEquals(24, resolveSourceBits(C.ENCODING_PCM_24BIT, 16))
        assertEquals(24, resolveSourceBits(C.ENCODING_PCM_24BIT_BIG_ENDIAN, 16))
        assertEquals(32, resolveSourceBits(C.ENCODING_PCM_32BIT, 16))
        assertEquals(32, resolveSourceBits(C.ENCODING_PCM_32BIT_BIG_ENDIAN, 16))
    }

    @Test
    fun floatEncodingUsesTheScannedTrackDepthOrDefaultsTo24() {
        assertEquals(16, resolveSourceBits(C.ENCODING_PCM_FLOAT, 16))
        assertEquals(24, resolveSourceBits(C.ENCODING_PCM_FLOAT, 24))
        assertEquals(32, resolveSourceBits(C.ENCODING_PCM_FLOAT, 32))
        assertEquals(24, resolveSourceBits(C.ENCODING_PCM_FLOAT, 0))
        assertEquals(24, resolveSourceBits(C.ENCODING_PCM_FLOAT, -4))
        // Out-of-range scanned values are clamped into the driver's supported 16..32 bits.
        assertEquals(16, resolveSourceBits(C.ENCODING_PCM_FLOAT, 8))
        assertEquals(32, resolveSourceBits(C.ENCODING_PCM_FLOAT, 64))
    }

    @Test
    fun dsdIsSentDirectlyOnlyWithALiveDriverAndWireTransport() {
        assertFalse(canSendDsdDirectly(live = false, route = UsbDsdRoute.Native))
        assertFalse(canSendDsdDirectly(live = false, route = UsbDsdRoute.Dop))
        assertFalse(canSendDsdDirectly(live = true, route = null))
        // Native/DoP go straight to the sink; the PCM fallback belongs to DsdPcmAudioRenderer.
        assertTrue(canSendDsdDirectly(live = true, route = UsbDsdRoute.Native))
        assertTrue(canSendDsdDirectly(live = true, route = UsbDsdRoute.Dop))
        assertFalse(canSendDsdDirectly(live = true, route = UsbDsdRoute.Pcm(88_200)))
    }
}
