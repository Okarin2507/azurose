package dev.okarin.azurose.playback

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.azurose_bridge.BitPerfectKindU

/**
 * WP6.3 pure helpers: the equal-power fade curve (must match the Rust core curve the engine
 * used on desktop), the per-side fade volumes, the bit-perfect verdict for the output
 * status, and the `[previous?, current, next?]` session window slice.
 */
class WindowCrossfadeTest {

    private fun gains(t: Double, base: Double = 1.0) =
        AzuroseMobileBackend.equalPowerGains(t, base)

    @Test
    fun equalPowerEndpoints() {
        val (out0, in0) = gains(0.0, 0.8)
        assertEquals(0.8, out0, 1e-9)
        assertEquals(0.0, in0, 1e-9)
        val (out1, in1) = gains(1.0, 0.8)
        // cos(pi/2) is ~6e-17, whose cube root is ~4e-6 (the Rust core test allows 1e-4).
        assertTrue("fadeOut at t=1 was $out1", out1 < 1e-4)
        assertEquals(0.8, in1, 1e-9)
    }

    @Test
    fun equalPowerMidpointMatchesTheCoreCurve() {
        // Core: cos(pi/4)^(1/3) * 0.8 = 0.712718... on both sides at t=0.5.
        val (out, inn) = gains(0.5, 0.8)
        assertEquals(0.712718, out, 1e-5)
        assertEquals(0.712718, inn, 1e-5)
        assertEquals(out, inn, 1e-12)
    }

    @Test
    fun equalPowerClampsAndIsMonotonic() {
        assertEquals(gains(1.0), gains(1.7))
        assertEquals(gains(0.0), gains(-0.4))
        assertEquals(gains(1.0, 0.0), 0.0 to 0.0)
        var prevOut = Double.MAX_VALUE
        var prevIn = -1.0
        for (i in 0..20) {
            val (out, inn) = gains(i / 20.0)
            assertTrue("fadeOut rose at step $i", out <= prevOut + 1e-12)
            assertTrue("fadeIn fell at step $i", inn >= prevIn - 1e-12)
            prevOut = out
            prevIn = inn
        }
    }

    @Test
    fun fadeVolumesShapeBothSidesAndHonorMute() {
        val (out0, in0) = AzuroseMobileBackend.fadeVolumes(0.0, 0.8f, null, -6.0206, muted = false)
        assertEquals(0.8f, out0, 1e-6f)
        assertEquals(0f, in0, 1e-6f)
        val (out1, in1) = AzuroseMobileBackend.fadeVolumes(1.0, 0.8f, null, -6.0206, muted = false)
        assertTrue("out at t=1 was $out1", out1 < 1e-4f)
        // -6.02 dB incoming attenuation scales its side down to ~0.4 at the end.
        assertEquals(0.4f, in1, 0.001f)
        val (mOut, mIn) = AzuroseMobileBackend.fadeVolumes(0.5, 0.8f, null, null, muted = true)
        assertEquals(0f, mOut, 1e-9f)
        assertEquals(0f, mIn, 1e-9f)
    }

    @Test
    fun bitPerfectVerdictMatrix() {
        assertEquals(
            BitPerfectKindU.UNKNOWN to "",
            AzuroseMobileBackend.bitPerfectFor(direct = false, specActive = false, dsd = false),
        )
        assertEquals(
            BitPerfectKindU.DIRECT to "USB DAC (direct)",
            AzuroseMobileBackend.bitPerfectFor(direct = true, specActive = false, dsd = false),
        )
        assertEquals(
            BitPerfectKindU.PERFECT to "Bit-perfect · USB DAC",
            AzuroseMobileBackend.bitPerfectFor(direct = true, specActive = true, dsd = false),
        )
        assertEquals(
            BitPerfectKindU.PERFECT to "Bit-perfect · USB DAC (DSD)",
            AzuroseMobileBackend.bitPerfectFor(direct = true, specActive = true, dsd = true),
        )
    }

    @Test
    fun bitPerfectVerdictDemotesAlteredPcm() {
        // Lossy decode, bit-depth truncation and DSD-to-PCM conversion all reach the DAC
        // altered, so a live direct stream is only `Direct`, never `Perfect`.
        // (lossy, bitDepthTruncated, dsdToPcm) — each alone demotes the verdict.
        for ((lossy, truncated, dsdToPcm) in listOf(
            Triple(true, false, false),
            Triple(false, true, false),
            Triple(false, false, true),
        )) {
            assertEquals(
                "lossy=$lossy truncated=$truncated dsdToPcm=$dsdToPcm",
                BitPerfectKindU.DIRECT,
                AzuroseMobileBackend.bitPerfectFor(
                    direct = true,
                    specActive = true,
                    dsd = false,
                    lossy = lossy,
                    bitDepthTruncated = truncated,
                    dsdToPcm = dsdToPcm,
                ).first,
            )
        }
        // Native DSD stays perfect even if the PCM-side flags would demote a PCM stream.
        assertEquals(
            BitPerfectKindU.PERFECT,
            AzuroseMobileBackend.bitPerfectFor(
                direct = true,
                specActive = true,
                dsd = true,
                lossy = true,
                bitDepthTruncated = true,
                dsdToPcm = true,
            ).first,
        )
    }

    @Test
    fun savedReplacementMigratesOnlyTheLegacyUsbSpelling() {
        // `usb-direct` is never erased: a missing DAC falls back session-only instead.
        assertEquals(null, AzuroseMobileBackend.savedReplacementFor("usb-direct", dacAvailable = true))
        assertEquals(null, AzuroseMobileBackend.savedReplacementFor("usb-direct", dacAvailable = false))
        assertEquals("usb-direct", AzuroseMobileBackend.savedReplacementFor("usb", dacAvailable = true))
        assertEquals("auto", AzuroseMobileBackend.savedReplacementFor("usb", dacAvailable = false))
        assertEquals(null, AzuroseMobileBackend.savedReplacementFor("auto", dacAvailable = false))
        assertEquals(null, AzuroseMobileBackend.savedReplacementFor("alsa/hw:CARD=P,DEV=0", dacAvailable = false))
    }

    @Test
    fun usbDirectBlocksFadesWhileTheGaplessWindowStillCarriesTheNextItem() {
        // Direct USB bit-perfect stays one-stream: the backend refuses to begin a fade.
        assertNotNull(
            AzuroseMobileBackend.crossfadeBlockedReason(
                direct = true,
                currentRate = 44_100,
                durationMs = 5_000,
            ),
        )
        // Shared output with a short enough track may fade again after leaving Direct.
        assertNull(
            AzuroseMobileBackend.crossfadeBlockedReason(
                direct = false,
                currentRate = 44_100,
                durationMs = 5_000,
            ),
        )
        // Gapless is unaffected: the window still pre-appends [current, next] (and previous).
        val items = listOf("a", "b", "c", "d")
        assertEquals(listOf("a", "b", "c") to 1, windowAround(items, 1))
        // After an automatic gapless advance to `b` (old previous dropped), the window is
        // [b, c] until the engine re-syncs its next slot.
        assertEquals(listOf("b", "c") to 0, windowAround(items.drop(1), 0))
    }

    @Test
    fun windowAroundSlicesPreviousCurrentNext() {
        val items = (0 until 5).toList()
        assertEquals(listOf(0, 1) to 0, windowAround(items, 0))
        assertEquals(listOf(0, 1, 2) to 1, windowAround(items, 1))
        assertEquals(listOf(1, 2, 3) to 1, windowAround(items, 2))
        assertEquals(listOf(3, 4) to 1, windowAround(items, 4))
        assertEquals(listOf(0), windowAround(listOf(0), 0).first)
        assertEquals(0, windowAround(listOf(0), 0).second)
        assertEquals(emptyList<Int>() to 0, windowAround(emptyList<Int>(), 0))
        assertEquals(items to 0, windowAround(items, 9))
    }
}
