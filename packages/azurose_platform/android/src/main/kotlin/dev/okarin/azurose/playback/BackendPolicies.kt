package dev.okarin.azurose.playback

import androidx.media3.common.MediaMetadata
import kotlin.math.pow
import kotlin.math.roundToInt
import uniffi.azurose_bridge.BitPerfectKindU
import uniffi.azurose_bridge.BitPerfectReasonU
import uniffi.azurose_bridge.ReplayGainTagsU
import uniffi.azurose_bridge.SnapshotU
import uniffi.azurose_bridge.UsbDriverException
import uniffi.azurose_bridge.UsbHardwareVolumeDto
import dev.okarin.azurose.playback.dsd.Dsd

/** How a USB direct sink failure should fall back to shared output. */
internal enum class UsbStreamFailureKind { Disconnected, UnsupportedRate, BackendFailed }

/** One track format on Direct USB; the rejected-format cache keys on rate and channels. */
internal data class UsbFormatKey(val rate: Int, val channels: Int) {
    companion object {
        /** Normalises unknown channel counts (0/negative) to stereo. */
        fun of(rate: Int, channels: Int): UsbFormatKey =
            UsbFormatKey(rate, channels.takeIf { it > 0 } ?: 2)
    }
}

/** What the main-thread resync/rebuild guard should do for the active track. */
internal enum class UsbReadyAction { UseUsbPlayer, CloseSession }

/** The bit-perfect verdict crossing the bridge: kind, display text and coded reasons. */
internal data class BitPerfectVerdict(
    val kind: BitPerfectKindU,
    val text: String,
    val reasons: List<BitPerfectReasonU>,
)

/** Outcome of swapping a Direct USB handle to the shared player. */
internal data class SharedSwapResult(val swapped: Boolean, val wasPlaying: Boolean)


/**
 * Output stages for one track's ReplayGain offset: the processor boost (boosts only), the
 * software volume attenuation (attenuation only), and the DAC Feature Unit dB offset on direct
 * USB. On Direct USB the processors and software volume always stay at unity (bit-perfect
 * bypass); only the hardware gain offset may carry the tag.
 */
internal data class ReplayGainStage(
    val processorBoost: Float,
    val volumeAttenuation: Float,
    val hardwareReplayGainDb: Float?,
)

/**
 * WP10.4: video-output state for the backend. Pure and testable: the backend wires the
 * callbacks to its current ExoPlayer on the main thread. `enable` attaches a surface that is
 * already present; `setSurface` attaches/clears as the Flutter SurfaceProducer comes and goes;
 * `disable` clears the player surface without touching audio.
 */
internal class VideoOutputController<T>(
    private val attach: (T) -> Unit,
    private val detach: () -> Unit,
) {
    @Volatile
    var enabled: Boolean = false
        private set

    @Volatile
    var maxHeight: Int = 0
        private set

    @Volatile
    var surface: T? = null
        private set

    fun supportsVideo(): Boolean = true

    fun enable(maxHeight: Int) {
        this.maxHeight = maxHeight.coerceAtLeast(0)
        enabled = true
        surface?.let(attach)
    }

    fun disable() {
        enabled = false
        detach()
    }

    fun setSurface(surface: T?) {
        this.surface = surface
        if (surface == null) {
            detach()
        } else if (enabled) {
            attach(surface)
        }
    }

    /** Releases the references on shutdown without calling back into a released player. */
    fun reset() {
        enabled = false
        maxHeight = 0
        surface = null
    }
}

/**
 * Pure, unit-testable playback, crossfade, ReplayGain, and USB Direct routing policies
 * extracted from [AzuroseMobileBackend].
 */
internal object BackendPolicies {
    /**
     * The equal-power curve, matching `azurose_core::backend::equal_power_gains` exactly
     * (cos/sin to the cube root, so the two gains keep constant power): `(fadeOut, fadeIn)`
     * for progress [t] at base volume [baseVol]. Pure (unit-testable).
     */
    internal fun equalPowerGains(t: Double, baseVol: Double): Pair<Double, Double> {
        val clampedT = t.coerceIn(0.0, 1.0)
        val base = baseVol.coerceIn(0.0, 1.0)
        val theta = clampedT * (Math.PI / 2.0)
        // Cube root via pow(1/3): the core uses `cbrt`; the difference is far below
        // anything audible (and below the unit tests' tolerance).
        val fadeOut = base * kotlin.math.cos(theta).coerceAtLeast(0.0).pow(1.0 / 3.0)
        val fadeIn = base * kotlin.math.sin(theta).coerceAtLeast(0.0).pow(1.0 / 3.0)
        return fadeOut to fadeIn
    }

    /**
     * Player volumes at fade progress [t]: each side's effective volume (engine volume ×
     * its ReplayGain attenuation, muted = 0) shaped by its equal-power curve. Pure.
     */
    internal fun fadeVolumes(
        t: Double,
        engineVolume: Float,
        currentGainDb: Double?,
        nextGainDb: Double?,
        muted: Boolean,
    ): Pair<Float, Float> {
        val (fadeOut, fadeIn) = equalPowerGains(t, 1.0)
        val out = scaledVolume(engineVolume, currentGainDb, muted) * fadeOut.toFloat()
        val inn = scaledVolume(engineVolume, nextGainDb, muted) * fadeIn.toFloat()
        return out to inn
    }

    /**
     * Whether a new track should try to reopen Direct USB after an earlier fallback: only
     * when the user wants Direct, the player is currently shared, the rate is known, and
     * its exact (rate, channels) format is not the one this DAC just rejected. Pure.
     */
    internal fun shouldRetryDirectUsb(
        preferred: Boolean,
        handleDirect: Boolean,
        trackRate: Int,
        trackChannels: Int,
        rejectedFormat: UsbFormatKey?,
    ): Boolean = preferred && !handleDirect && trackRate > 0 &&
        UsbFormatKey.of(trackRate, trackChannels) != rejectedFormat

    /**
     * Whether a track at [rate] may be prepared on the current output: always on shared,
     * otherwise (Direct USB) only when the rate is known to be supported. Unknown rates
     * (<= 0) defer to the sink's configure error path. Pure (unit-testable).
     */
    internal fun directUsbAllowsTrack(
        direct: Boolean,
        rate: Int,
        supportsTrack: (Int) -> Boolean,
    ): Boolean = !direct || rate <= 0 || supportsTrack(rate)

    /**
     * The main-thread resync/rebuild guard for an open USB session: use the USB player
     * only when the active track's exact (rate, channels) is supported. Pure.
     */
    internal fun usbReadyAction(
        rate: Int,
        channels: Int,
        supportsTrack: (Int, Int) -> Boolean,
    ): UsbReadyAction =
        if (directUsbAllowsTrack(true, rate) { supportsTrack(rate, channels) }) {
            UsbReadyAction.UseUsbPlayer
        } else {
            UsbReadyAction.CloseSession
        }

    /** Records the failing format only for UnsupportedRate sink failures. Pure. */
    internal fun rejectedFormatForStreamFailure(
        kind: UsbStreamFailureKind,
        format: UsbFormatKey?,
    ): UsbFormatKey? = if (kind == UsbStreamFailureKind.UnsupportedRate) format else null

    /** A reconnect-kernel close resets the DAC Feature Unit ReplayGain when it exists. Pure. */
    internal fun shouldResetUsbReplayGainBeforeClose(
        reconnectKernel: Boolean,
        hasHardwareVolume: Boolean,
    ): Boolean = reconnectKernel && hasHardwareVolume

    /**
     * Keeps the user's Direct USB intent across a missing DAC / startup fallback to shared
     * output, while an explicit live switch to a shared output clears it. Pure.
     */
    internal fun nextDirectPreference(previous: Boolean, requestDirect: Boolean, live: Boolean): Boolean =
        when {
            requestDirect -> true
            live -> false
            else -> previous
        }

    /** Settings reads may arm Direct USB intent but never clear it. Pure. */
    internal fun settingsDirectPreference(previous: Boolean, audioDevice: String): Boolean =
        previous || audioDevice == AzuroseMobileBackend.USB_DIRECT_ID

    /**
     * Classifies a [UsbDirectAudioSink] error: a lost session means the DAC disconnected, an
     * explicit UnsupportedRate asks for a demotion to shared output without an engine retry,
     * and anything else is a backend failure. Pure (unit-testable).
     */
    internal fun classifyUsbStreamFailure(err: Throwable, sessionOpen: Boolean): UsbStreamFailureKind =
        when {
            err is UsbDriverException.UnsupportedRate -> UsbStreamFailureKind.UnsupportedRate
            err is UsbDriverException.Disconnected || !sessionOpen -> UsbStreamFailureKind.Disconnected
            else -> UsbStreamFailureKind.BackendFailed
        }

    /**
     * Peak-limited ReplayGain gain in dB (matching Rust `ReplayGain::factor`):
     * clamps corrupt tags to [-40, 24] dB and prevents positive boosts from
     * clipping past 1.0 linear sample peak. Pure.
     */
    internal fun peakLimitedGainDb(gainDb: Double?, peak: Double?): Double? {
        if (gainDb == null || !gainDb.isFinite()) return null
        val clamped = gainDb.coerceIn(-40.0, 24.0)
        val p = peak ?: 0.0
        if (p <= 0.0 || !p.isFinite()) return clamped
        val factor = Math.pow(10.0, clamped / 20.0)
        return if (factor * p > 1.0) -20.0 * kotlin.math.log10(p) else clamped
    }

    /**
     * Selects and peak-limits the ReplayGain tag for [mode] (matching Rust
     * `ReplayGain::factor`): `(gain, peak)` are selected as a pair from
     * [itemGain] first (falling back to [detail]), and `"album"` falls back
     * to the track pair when album gain is absent. Pure.
     */
    internal fun gainDbForMode(
        mode: String,
        itemGain: ReplayGainTagsU?,
        detail: uniffi.azurose_bridge.TrackDetailU?,
    ): Double? {
        val trackPair: Pair<Double?, Double?> = when {
            itemGain?.trackGainDb?.isFinite() == true ->
                itemGain.trackGainDb to itemGain.trackPeak
            else -> detail?.replayGainTrackDb to detail?.replayGainTrackPeak
        }
        return when (mode) {
            "track" -> peakLimitedGainDb(trackPair.first, trackPair.second)
            "album" -> {
                val albumPair: Pair<Double?, Double?> = when {
                    itemGain?.albumGainDb?.isFinite() == true ->
                        itemGain.albumGainDb to itemGain.albumPeak
                    detail?.replayGainAlbumDb?.isFinite() == true ->
                        detail.replayGainAlbumDb to detail.replayGainAlbumPeak
                    else -> trackPair
                }
                peakLimitedGainDb(albumPair.first, albumPair.second)
            }
            else -> null
        }
    }

    internal fun replayGainStage(
        direct: Boolean,
        hardwareVolume: Boolean,
        gainDb: Double?,
    ): ReplayGainStage {
        if (direct) {
            return ReplayGainStage(
                processorBoost = 1f,
                volumeAttenuation = 1f,
                hardwareReplayGainDb = if (hardwareVolume) (gainDb ?: 0.0).toFloat() else null,
            )
        }
        val db = gainDb ?: 0.0
        val factor = Math.pow(10.0, db / 20.0)
        return ReplayGainStage(
            processorBoost = if (db > 0.0) factor.toFloat() else 1f,
            volumeAttenuation = if (db < 0.0) factor.toFloat() else 1f,
            hardwareReplayGainDb = null,
        )
    }

    /**
     * Why a fade cannot run on the current output/track, or null when it may. Direct USB
     * (bit-perfect) always refuses fades; DSD tracks cannot be overlapped by the PCM spare;
     * non-positive durations are invalid. Pure (unit-testable).
     */
    internal fun crossfadeBlockedReason(direct: Boolean, currentRate: Int, durationMs: Long): String? =
        when {
            direct -> "crossfade not available on USB direct output"
            currentRate > 0 && Dsd.isDsdRate(currentRate) -> "crossfade not available for DSD"
            durationMs <= 0 -> "crossfade duration must be positive"
            else -> null
        }

    /**
     * Which saved device string to migrate at startup. Pure (unit-testable): only the
     * legacy `"usb"` spelling migrates (to the current id when a DAC is available, else
     * `auto`); `usb-direct` and everything else return `null` (no rewrite — a refused
     * direct select falls back session-only, preserving the saved setting).
     */
    internal fun savedReplacementFor(saved: String, dacAvailable: Boolean): String? =
        if (saved == "usb") {
            if (dacAvailable) AzuroseMobileBackend.USB_DIRECT_ID else "auto"
        } else {
            null
        }

    /**
     * The bit-perfect verdict for the output status: a direct stream whose USB clock has
     * locked to a spec is bit-perfect (PCM or untouched DSD); direct-but-not-streaming is
     * merely direct; shared output carries no verdict. Pure (unit-testable).
     */
    internal fun bitPerfectVerdictFor(
        direct: Boolean,
        specActive: Boolean,
        dsd: Boolean,
        lossy: Boolean = false,
        bitDepthTruncated: Boolean = false,
        dsdToPcm: Boolean = false,
    ): BitPerfectVerdict {
        if (!direct) return BitPerfectVerdict(BitPerfectKindU.UNKNOWN, "", emptyList())
        // Native/DoP DSD reaches the DAC as the DSD stream itself: untouched.
        if (specActive && dsd) {
            return BitPerfectVerdict(
                BitPerfectKindU.PERFECT,
                "Bit-perfect · USB DAC (DSD)",
                emptyList(),
            )
        }
        // PCM is perfect only when nothing was lossy-decoded, truncated to the wire
        // bit depth, or converted from DSD along the way.
        if (specActive && !lossy && !bitDepthTruncated && !dsdToPcm) {
            return BitPerfectVerdict(
                BitPerfectKindU.PERFECT,
                "Bit-perfect · USB DAC",
                emptyList(),
            )
        }
        val reasons = buildList {
            if (lossy) add(BitPerfectReasonU.LOSSY_CODEC)
            if (bitDepthTruncated) add(BitPerfectReasonU.BIT_DEPTH_REDUCTION)
            if (dsdToPcm) add(BitPerfectReasonU.RESAMPLING)
        }
        return BitPerfectVerdict(BitPerfectKindU.DIRECT, "USB DAC (direct)", reasons)
    }

    /** Pair-only view kept for existing callers/tests; `bitPerfectVerdictFor` also has reasons. */
    internal fun bitPerfectFor(
        direct: Boolean,
        specActive: Boolean,
        dsd: Boolean,
        lossy: Boolean = false,
        bitDepthTruncated: Boolean = false,
        dsdToPcm: Boolean = false,
    ): Pair<BitPerfectKindU, String> =
        bitPerfectVerdictFor(
            direct = direct,
            specActive = specActive,
            dsd = dsd,
            lossy = lossy,
            bitDepthTruncated = bitDepthTruncated,
            dsdToPcm = dsdToPcm,
        ).let { it.kind to it.text }

    /** Coded reasons matching the shared-path alteration string. Pure. */
    internal fun alterationReasonsU(alteration: String?): List<BitPerfectReasonU> = when (alteration) {
        "EQ" -> listOf(BitPerfectReasonU.EQUALIZER)
        "ReplayGain" -> listOf(BitPerfectReasonU.REPLAY_GAIN)
        else -> emptyList()
    }

    /** Coded reasons for all active DSP alterations on the shared path (empty on direct USB). */
    internal fun sharedPathReasonsU(
        direct: Boolean,
        peqActive: Boolean,
        gainDb: Double?,
    ): List<BitPerfectReasonU> {
        if (direct) return emptyList()
        return buildList {
            if (peqActive) add(BitPerfectReasonU.EQUALIZER)
            if (gainDb != null && gainDb != 0.0) add(BitPerfectReasonU.REPLAY_GAIN)
        }
    }

    /**
     * Player volume for an engine volume + track gain + mute state. Pure (unit-testable):
     * muted is always 0, attenuation (negative gain) scales down here, boosts are the
     * ReplayGain processor's job and pass through at the engine volume.
     */
    internal fun scaledVolume(engineVolume: Float, gainDb: Double?, muted: Boolean): Float {
        if (muted) return 0f
        val db = gainDb ?: 0.0
        val attenuation = if (db < 0) Math.pow(10.0, db / 20.0).toFloat() else 1f
        return (engineVolume.coerceIn(0f, 1f) * attenuation).coerceIn(0f, 1f)
    }

    /**
     * Target DAC hardware volume (`0..1`) when entering Direct USB from shared output: matches the
     * effective shared listening level (`STREAM_MUSIC * appVolume`) instead of jumping to 100%
     * when the app scalar is 1.0 while the phone's media volume was turned down. Pure.
     */
    internal fun directHardwareVolumeFromShared(
        systemFraction: Float,
        appVolume: Float,
        muted: Boolean,
    ): Float {
        if (muted) return 0f
        val sys = if (systemFraction.isFinite()) systemFraction.coerceIn(0f, 1f) else 0f
        val app = if (appVolume.isFinite()) appVolume.coerceIn(0f, 1f) else 0f
        return (sys * app).coerceIn(0f, 1f)
    }

    /**
     * Converts a normalized `0..1` volume level into an Android `STREAM_MUSIC` index in
     * `[minIndex, maxIndex]`. When [capToCurrentIndex] is non-null (cable unplug falling back to
     * phone speaker), never raises the destination route above its current step. Pure.
     */
    internal fun sharedSystemStreamStep(
        targetFraction: Float,
        minIndex: Int,
        maxIndex: Int,
        capToCurrentIndex: Int? = null,
    ): Int {
        if (maxIndex <= minIndex) return minIndex
        val norm = if (targetFraction.isFinite()) targetFraction.coerceIn(0f, 1f) else 0f
        val desired = (minIndex + ((maxIndex - minIndex) * norm).roundToInt())
            .coerceIn(minIndex, maxIndex)
        return if (capToCurrentIndex != null) {
            minOf(desired, capToCurrentIndex.coerceIn(minIndex, maxIndex))
        } else {
            desired
        }
    }

    /**
     * App software volume scalar to apply after leaving Direct USB: when Android's `STREAM_MUSIC`
     * was synced to the DAC level, restore the pre-Direct app volume so shared playback is not
     * double-attenuated; otherwise keep the DAC level on the software scalar to prevent a jump.
     */
    internal fun sharedVolumeAfterLeavingDirect(
        dacVolume: Float,
        preDirectAppVolume: Float,
        systemVolumeSynced: Boolean,
    ): Float {
        val fallback = if (dacVolume.isFinite()) dacVolume.coerceIn(0f, 1f) else 0.5f
        if (!systemVolumeSynced) return fallback
        return if (preDirectAppVolume.isFinite()) preDirectAppVolume.coerceIn(0f, 1f) else 1f
    }

    internal fun shouldStartMediaServiceForPlayback(
        released: Boolean,
        mediaServiceAlive: Boolean,
    ): Boolean = !released && !mediaServiceAlive

    internal fun fallbackMediaMetadata(
        itemKey: String,
        snapshot: SnapshotU?,
    ): MediaMetadata? {
        if (snapshot == null || snapshot.currentKey != itemKey) return null
        val title = snapshot.currentTitle.takeIf { it.isNotBlank() } ?: return null
        val builder = MediaMetadata.Builder()
            .setTitle(title)
            .setIsPlayable(true)
            .setIsBrowsable(false)
        if (snapshot.durationS > 0.0 && snapshot.durationS.isFinite()) {
            builder.setDurationMs((snapshot.durationS * 1000.0).toLong())
        }
        return builder.build()
    }

    internal fun nextRepeat(current: String): String = when (current) {
        "off" -> "all"
        "all" -> "one"
        else -> "off"
    }
}

/**
 * Projection of the exact engine snapshot and USB-volume fields that [AzurosePlayer.getState]
 * exposes to Media3's `MediaSession`. Comparing this projection before calling
 * `AzurosePlayer.invalidateState()` suppresses redundant session broadcasts when unrelated
 * snapshot fields (position ticks, stream metadata, library counts) change.
 */
internal data class SessionStateProjection(
    val hasSnapshot: Boolean,
    val canNext: Boolean,
    val canPrevious: Boolean,
    val shuffle: Boolean,
    val repeatMode: String,
    val usbVolumeStep: Int?,
) {
    companion object {
        fun from(
            snapshot: SnapshotU?,
            usbDirect: Boolean,
            usbVolume: UsbHardwareVolumeDto?,
        ): SessionStateProjection {
            val step = if (usbDirect && usbVolume != null && usbVolume.normalized.isFinite()) {
                (usbVolume.normalized * AzurosePlayer.USB_VOLUME_STEPS)
                    .roundToInt()
                    .coerceIn(0, AzurosePlayer.USB_VOLUME_STEPS)
            } else {
                null
            }
            return if (snapshot == null) {
                SessionStateProjection(
                    hasSnapshot = false,
                    canNext = false,
                    canPrevious = false,
                    shuffle = false,
                    repeatMode = "",
                    usbVolumeStep = step,
                )
            } else {
                SessionStateProjection(
                    hasSnapshot = true,
                    canNext = snapshot.canNext,
                    canPrevious = snapshot.canPrevious,
                    shuffle = snapshot.shuffle,
                    repeatMode = snapshot.repeatMode,
                    usbVolumeStep = step,
                )
            }
        }
    }
}
