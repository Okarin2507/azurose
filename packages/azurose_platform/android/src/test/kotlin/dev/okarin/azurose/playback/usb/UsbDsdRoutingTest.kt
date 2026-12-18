package dev.okarin.azurose.playback.usb

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import uniffi.azurose_bridge.UsbDsdTransport

/**
 * Route selection (native DSD / DoP / PCM decimation) and its format validation. The PCM-rate
 * table itself lives in Rust (`azurose_core::dsd_pcm::pick_pcm_rate`); here an injected decimator
 * lets the pure routing policy be tested without the native library.
 */
class UsbDsdRoutingTest {

    private val dsd64 = 2_822_400
    private val dsd128 = 5_644_800

    @Test
    fun autoPrefersNativeWhenSupported() {
        val route = UsbDsdRouting.route(
            mode = UsbDsdMode.AUTO,
            dsdRate = dsd64,
            channels = 2,
            dacRates = listOf(44_100),
            supports = { it == UsbDsdTransport.NATIVE },
        )
        assertEquals(UsbDsdRoute.Native, route)
        assertEquals(UsbDsdTransport.NATIVE, route?.transport)
    }

    @Test
    fun nativeModeUsesNativeAndElseFallsBackToPcm() {
        assertEquals(
            UsbDsdRoute.Native,
            UsbDsdRouting.route(
                mode = UsbDsdMode.NATIVE,
                dsdRate = dsd64,
                channels = 2,
                dacRates = listOf(44_100, 88_200),
                pcmRateFor = { _, _ -> 88_200 },
                supports = { it == UsbDsdTransport.NATIVE },
            ),
        )
        val fallback = UsbDsdRouting.route(
            mode = UsbDsdMode.NATIVE,
            dsdRate = dsd128,
            channels = 2,
            dacRates = listOf(176_400),
            pcmRateFor = { _, rates -> rates.maxOrNull() ?: 0 },
            supports = { false },
        )
        assertEquals(UsbDsdRoute.Pcm(176_400), fallback)
        assertNull(fallback?.transport)
    }

    @Test
    fun autoFallsBackToPcmNeverDop() {
        val asked = mutableListOf<UsbDsdTransport>()
        var askedRate = -1
        var askedRates: List<Int>? = null
        val route = UsbDsdRouting.route(
            mode = UsbDsdMode.AUTO,
            dsdRate = dsd64,
            channels = 2,
            dacRates = listOf(44_100, 88_200),
            pcmRateFor = { rate, rates ->
                askedRate = rate
                askedRates = rates
                if (rates.contains(88_200)) 88_200 else 0
            },
            supports = { transport ->
                asked += transport
                // A DAC supporting DoP but not native DSD must not be fed DoP in AUTO mode.
                transport == UsbDsdTransport.DOP
            },
        )
        assertEquals(UsbDsdRoute.Pcm(88_200), route)
        assertEquals(listOf(UsbDsdTransport.NATIVE), asked)
        assertEquals(dsd64, askedRate)
        assertEquals(listOf(44_100, 88_200), askedRates)
    }

    @Test
    fun dopModeUsesDopOnlyWhenSupported() {
        val route = UsbDsdRouting.route(
            mode = UsbDsdMode.DOP,
            dsdRate = dsd64,
            channels = 2,
            dacRates = listOf(44_100),
            supports = { it == UsbDsdTransport.DOP },
        )
        assertEquals(UsbDsdRoute.Dop, route)
        assertEquals(UsbDsdTransport.DOP, route?.transport)
    }

    @Test
    fun dopModeDoesNotSubstituteNativeAndFallsBackToPcm() {
        val route = UsbDsdRouting.route(
            mode = UsbDsdMode.DOP,
            dsdRate = dsd64,
            channels = 2,
            dacRates = listOf(88_200),
            pcmRateFor = { _, _ -> 88_200 },
            supports = { it == UsbDsdTransport.NATIVE },
        )
        assertEquals(UsbDsdRoute.Pcm(88_200), route)
    }

    @Test
    fun pcmModeNeverAsksAboutTransports() {
        val route = UsbDsdRouting.route(
            mode = UsbDsdMode.PCM,
            dsdRate = dsd64,
            channels = 2,
            dacRates = listOf(96_000),
            pcmRateFor = { _, rates -> rates.firstOrNull() ?: 0 },
            supports = { throw AssertionError("transports must not be consulted in PCM mode") },
        )
        assertEquals(UsbDsdRoute.Pcm(96_000), route)
    }

    @Test
    fun pcmModeFallsBackToNullWhenNoPcmRateFits() {
        assertNull(
            UsbDsdRouting.route(
                mode = UsbDsdMode.PCM,
                dsdRate = dsd64,
                channels = 2,
                dacRates = listOf(44_100),
                pcmRateFor = { _, _ -> 0 },
                supports = { throw AssertionError("transports must not be consulted in PCM mode") },
            ),
        )
    }

    @Test
    fun invalidFormatIsRejectedBeforeAnyTransportCheck() {
        for (mode in UsbDsdMode.entries) {
            // A zero DSD rate or zero channels used to return Native when the DAC advertised
            // the alternate setting; it must be unplayable in every mode instead.
            assertNull(
                "mode=$mode rate=0",
                UsbDsdRouting.route(
                    mode = mode,
                    dsdRate = 0,
                    channels = 2,
                    dacRates = listOf(44_100),
                    pcmRateFor = { _, _ -> 88_200 },
                    supports = { throw AssertionError("invalid format must not query transports") },
                ),
            )
            assertNull(
                "mode=$mode channels=0",
                UsbDsdRouting.route(
                    mode = mode,
                    dsdRate = dsd64,
                    channels = 0,
                    dacRates = listOf(44_100),
                    pcmRateFor = { _, _ -> 88_200 },
                    supports = { throw AssertionError("invalid format must not query transports") },
                ),
            )
        }
    }

    @Test
    fun zeroDsdRateIsUnplayable() {
        assertNull(
            UsbDsdRouting.route(
                mode = UsbDsdMode.NATIVE,
                dsdRate = 0,
                channels = 2,
                dacRates = listOf(44_100),
                supports = { false },
            ),
        )
    }

    @Test
    fun routeTransportMapsOnlyNativeAndDop() {
        assertEquals(UsbDsdTransport.NATIVE, UsbDsdRoute.Native.transport)
        assertEquals(UsbDsdTransport.DOP, UsbDsdRoute.Dop.transport)
        assertNull(UsbDsdRoute.Pcm(88_200).transport)
    }

    @Test
    fun modeParsesSettingsKeysWithAutoFallback() {
        assertEquals(UsbDsdMode.AUTO, UsbDsdMode.parse("auto"))
        assertEquals(UsbDsdMode.NATIVE, UsbDsdMode.parse("native"))
        assertEquals(UsbDsdMode.DOP, UsbDsdMode.parse("dop"))
        assertEquals(UsbDsdMode.PCM, UsbDsdMode.parse("pcm"))
        assertEquals(UsbDsdMode.AUTO, UsbDsdMode.parse(null))
        assertEquals(UsbDsdMode.AUTO, UsbDsdMode.parse("bogus"))
    }
}
