package dev.okarin.azurose.playback.usb

import uniffi.azurose_bridge.UsbDsdTransport
import uniffi.azurose_bridge.dsdPcmRate

/** User preference for DSD on a Direct USB DAC (settings key `AndroidUsbDsdMode`). */
enum class UsbDsdMode(val key: String) {
    /** Native DSD when the DAC exposes it, otherwise PCM (never DoP: a DAC that does not detect
     *  DoP plays it as loud noise, and its descriptors cannot tell us). */
    AUTO("auto"),

    /** Native DSD only, otherwise PCM. */
    NATIVE("native"),

    /** DoP (DSD over 24-bit PCM) for DACs that support it without native DSD; else PCM. */
    DOP("dop"),

    /** Always decode DSD to PCM. */
    PCM("pcm"),
    ;

    companion object {
        fun parse(key: String?): UsbDsdMode = entries.firstOrNull { it.key == key } ?: AUTO
    }
}

/** How one DSD track reaches the DAC. */
sealed interface UsbDsdRoute {
    /** Untouched DSD on the DAC's native-DSD alternate setting. */
    data object Native : UsbDsdRoute

    /** Untouched DSD bits packed as DoP. */
    data object Dop : UsbDsdRoute

    /** Decoded to PCM at [rate] (a rate the DAC runs natively). */
    data class Pcm(val rate: Int) : UsbDsdRoute

    val transport: UsbDsdTransport?
        get() = when (this) {
            Native -> UsbDsdTransport.NATIVE
            Dop -> UsbDsdTransport.DOP
            is Pcm -> null
        }
}

object UsbDsdRouting {
    /**
     * Highest PCM rate DSD is decoded to. Above it the decimator keeps only its first stage and
     * DSD's large ultrasonic noise would reach the DAC almost untouched.
     */
    const val MAX_PCM_RATE = 176_400

    /**
     * Picks the route for [dsdRate] / [channels] under [mode]. [supports] asks the DAC whether a
     * transport works; [dacRates] are the PCM rates it runs. Null when nothing can play it.
     *
     * [pcmRateFor] resolves the decimated PCM rate; it defaults to the Rust decimator's table and
     * is injectable so the routing policy is testable without the native library.
     */
    fun route(
        mode: UsbDsdMode,
        dsdRate: Int,
        channels: Int,
        dacRates: List<Int>,
        pcmRateFor: (Int, List<Int>) -> Int = { rate, rates -> pcmRate(rate, rates) },
        supports: (UsbDsdTransport) -> Boolean,
    ): UsbDsdRoute? {
        // An invalid format cannot play natively or as DoP either: validate before asking the
        // DAC about transports (the native path used to return Native for a 0-rate/channel 0
        // descriptor and crashed the stream later).
        if (channels <= 0 || dsdRate <= 0) return null
        when (mode) {
            UsbDsdMode.AUTO, UsbDsdMode.NATIVE -> if (supports(UsbDsdTransport.NATIVE)) return UsbDsdRoute.Native
            UsbDsdMode.DOP -> if (supports(UsbDsdTransport.DOP)) return UsbDsdRoute.Dop
            UsbDsdMode.PCM -> Unit
        }
        val rate = pcmRateFor(dsdRate, dacRates)
        return if (rate > 0) UsbDsdRoute.Pcm(rate) else null
    }

    /** Best decimated PCM rate the DAC runs (0 if none). An empty [dacRates] accepts any rate. */
    fun pcmRate(dsdRate: Int, dacRates: List<Int>): Int =
        dsdPcmRate(dsdRate.toUInt(), MAX_PCM_RATE.toUInt(), dacRates.map { it.toUInt() }).toInt()
}
