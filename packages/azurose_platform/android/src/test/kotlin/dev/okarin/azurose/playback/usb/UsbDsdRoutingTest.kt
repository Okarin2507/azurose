package dev.okarin.azurose.playback.usb

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import uniffi.azurose_bridge.UsbDsdTransport

/**
 * Route selection short-circuits that never reach the Rust `dsdPcmRate` call (which needs
 * the native library, unavailable on the JVM). The PCM-rate table itself is covered by the
 * Rust `dsd_pcm_rate` tests in `crates/azurose-bridge`.
 */
class UsbDsdRoutingTest {

    @Test
    fun autoPrefersNativeWhenSupported() {
        val route = UsbDsdRouting.route(
            mode = UsbDsdMode.AUTO,
            dsdRate = 2_822_400,
            channels = 2,
            dacRates = listOf(44_100),
            supports = { it == UsbDsdTransport.NATIVE },
        )
        assertEquals(UsbDsdRoute.Native, route)
        assertEquals(UsbDsdTransport.NATIVE, route?.transport)
    }

    @Test
    fun dopModeUsesDopOnlyWhenSupported() {
        val route = UsbDsdRouting.route(
            mode = UsbDsdMode.DOP,
            dsdRate = 2_822_400,
            channels = 2,
            dacRates = listOf(44_100),
            supports = { it == UsbDsdTransport.DOP },
        )
        assertEquals(UsbDsdRoute.Dop, route)
    }

    @Test
    fun pcmModeNeverAsksAboutTransports() {
        // channels <= 0 short-circuits to null before any PCM-rate lookup.
        val route = UsbDsdRouting.route(
            mode = UsbDsdMode.PCM,
            dsdRate = 2_822_400,
            channels = 0,
            dacRates = listOf(44_100),
            supports = { throw AssertionError("transports must not be consulted in PCM mode") },
        )
        assertNull(route)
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
    fun modeParsesSettingsKeysWithAutoFallback() {
        assertEquals(UsbDsdMode.AUTO, UsbDsdMode.parse("auto"))
        assertEquals(UsbDsdMode.NATIVE, UsbDsdMode.parse("native"))
        assertEquals(UsbDsdMode.DOP, UsbDsdMode.parse("dop"))
        assertEquals(UsbDsdMode.PCM, UsbDsdMode.parse("pcm"))
        assertEquals(UsbDsdMode.AUTO, UsbDsdMode.parse(null))
        assertEquals(UsbDsdMode.AUTO, UsbDsdMode.parse("bogus"))
    }
}
