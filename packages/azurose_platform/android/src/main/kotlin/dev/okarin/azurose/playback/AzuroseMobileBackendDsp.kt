package dev.okarin.azurose.playback

import android.util.Log
import androidx.media3.common.Format
import dev.okarin.azurose.playback.dsd.Dsd
import dev.okarin.azurose.playback.dsp.PeqConfig
import uniffi.azurose_bridge.AudioFormatInfoU
import uniffi.azurose_bridge.DspChainU
import uniffi.azurose_bridge.MediaItemU
import uniffi.azurose_bridge.OutputStatusU
import uniffi.azurose_bridge.ReplayGainTagsU
import uniffi.azurose_bridge.StreamInfoU
import uniffi.azurose_bridge.TrackDetailU
import uniffi.azurose_bridge.UsbStreamSpecDto

// DSP, ReplayGain, volume and audio-path status helpers extracted from AzuroseMobileBackend
// (CLN-20). Every method keeps the exact threading contract documented on AzuroseMobileBackend.

internal fun AzuroseMobileBackend.applyDsp(chain: DspChainU?) {
    if (released) return
    applyDspTo(handle, chain)
    // Recompute ReplayGain immediately when the DSP chain arrives or changes live
    // (fixes mode toggles taking no effect until the next track, and the startup race
    // where `load` ran before `setDsp`). Use the passed `chain` rather than reading
    // `lastDspChain` again so queued updates never race each other.
    val mode = chain?.replayGainMode ?: "no"
    currentGainDb = gainDbFor(currentItemGain, currentDetail, mode)
    pendingNextGainDb = pendingNextItem?.let { gainDbFor(it.gain, pendingNextDetail, mode) }
    if (fadeActiveMain) {
        fadeNextGainDb = fadeNextItem?.let { gainDbFor(it.gain, fadeNextDetail, mode) }
        spareHandle?.let { spare ->
            spare.replayGain.gain = BackendPolicies.replayGainStage(
                direct = spare.usbDirect,
                hardwareVolume = false,
                gainDb = fadeNextGainDb,
            ).processorBoost
        }
    }
    applyReplayGainForCurrent()
}

internal fun AzuroseMobileBackend.applyDspTo(target: PlayerHandle, chain: DspChainU?) {
    // Direct USB bit-perfect: the sink has no processors attached; keep its handles
    // explicitly disabled as well so a stale config can never leak in on a future swap.
    if (target.usbDirect) {
        target.parametricEq.setConfig(PeqConfig())
        return
    }
    val peq = chain?.peq
    target.parametricEq.setConfig(
        PeqConfig(
            enabled = peq != null,
            effectivePreampDb = peq?.preampDb ?: 0.0,
            bands = peq?.bands ?: emptyList(),
        ),
    )
}

/** Recomputes the per-track gain from the last DSP chain + current item tags (main). */
internal fun AzuroseMobileBackend.applyReplayGain(item: MediaItemU, detail: TrackDetailU?) {
    currentItemGain = item.gain
    currentGainDb = gainDbFor(item.gain, detail)
    applyReplayGainForCurrent()
}

/** The peak-limited ReplayGain offset under [mode] (null = untagged/off). */
internal fun AzuroseMobileBackend.gainDbFor(
    itemGain: ReplayGainTagsU?,
    detail: TrackDetailU?,
    mode: String = lastDspChain?.replayGainMode ?: "no",
): Double? = BackendPolicies.gainDbForMode(
    mode = mode,
    itemGain = itemGain,
    detail = detail,
)

internal fun AzuroseMobileBackend.applyReplayGainForCurrent() {
    // Legacy split (see ReplayGainAudioProcessor): boosts go through the processor,
    // attenuation through player volume at the track boundary. On direct USB both stay
    // bypassed: the DAC Feature Unit carries the gain offset when it has hardware volume,
    // otherwise ReplayGain is skipped rather than touching PCM/DSD samples.
    val stage = BackendPolicies.replayGainStage(
        direct = handle.usbDirect,
        hardwareVolume = usbController.hasHardwareVolume(),
        gainDb = currentGainDb,
    )
    handle.replayGain.gain = stage.processorBoost
    if (handle.usbDirect) {
        handle.exo.volume = 1f
        stage.hardwareReplayGainDb?.let(::queueUsbReplayGain)
    } else {
        applyVolumeToCurrentPlayer()
    }
}

/** Coalesces DAC Feature Unit ReplayGain writes onto the serial USB executor. */
internal fun AzuroseMobileBackend.queueUsbReplayGain(gainDb: Float) {
    val start = synchronized(usbRgLock) {
        usbRgPendingDb = gainDb
        if (usbRgDraining) {
            false
        } else {
            usbRgDraining = true
            true
        }
    }
    if (!start) return
    submitUsb {
        try {
            while (true) {
                val next = synchronized(usbRgLock) {
                    val pending = usbRgPendingDb
                    usbRgPendingDb = null
                    if (pending == null) usbRgDraining = false
                    pending
                } ?: return@submitUsb
                usbController.setReplayGainDb(next)
            }
        } catch (e: Exception) {
            Log.w(AzuroseMobileBackend.TAG, "setReplayGainDb failed: ${e.message}")
            synchronized(usbRgLock) { usbRgDraining = false }
        }
    }
}

internal fun AzuroseMobileBackend.effectiveVolume(): Float =
    BackendPolicies.scaledVolume(lastEngineVolume, currentGainDb, isMuted)

internal fun AzuroseMobileBackend.applyVolumeToCurrentPlayer() {
    // ExoPlayer volume must be set on its application thread; callers include engine
    // threads (setVolume), so always hop. The assignment is idempotent.
    main.post {
        if (handle.usbDirect) return@post // bit-perfect path: the sink never scales samples
        if (fadeActiveMain) return@post // the fade curve owns both volumes until it ends
        handle.exo.volume = effectiveVolume()
    }
}

internal fun AzuroseMobileBackend.currentOutputStatus(): OutputStatusU {
    val direct = handle.usbDirect
    val spec = if (direct) usbController.activeStreamSpec() else null
    val sourceRate = currentDetail?.sampleRate ?: cachedAudioFormatU?.rate ?: 0
    val verdict = BackendPolicies.bitPerfectVerdictFor(
        direct = direct,
        specActive = spec != null,
        dsd = (spec?.dsdRate ?: 0u) > 0u,
        // `bitsPerSample == 0` is a lossy/unknown source (a lossy decode is never
        // bit-perfect), and a wire bit depth below the source depth truncates samples.
        lossy = spec != null && currentBits == 0,
        bitDepthTruncated = spec != null && currentBits > 0 && spec.bitResolution.toInt() < currentBits,
        dsdToPcm = spec != null && spec.dsdRate == 0u &&
            (currentIsDsd || Dsd.isDsdRate(sourceRate)),
    )
    return OutputStatusU(
        directActive = direct,
        bitPerfectKind = verdict.kind,
        bitPerfectText = verdict.text,
        bitPerfectReasons = verdict.reasons,
        volumeHint = if (direct) {
            if (usbController.hasHardwareVolume()) "Hardware volume on the DAC" else "Samples stay at 100%"
        } else {
            ""
        },
        mixerControl = null,
        bridgeNodeId = null,
        input = cachedAudioFormatU,
        output = outputFormatU(spec),
    )
}

/** The output side of the audio path: the USB stream spec when direct, else unknown (null). */
private fun AzuroseMobileBackend.outputFormatU(spec: UsbStreamSpecDto?): AudioFormatInfoU? {
    if (!handle.usbDirect) return null
    val s = spec ?: return cachedAudioFormatU
    return AudioFormatInfoU(
        format = if (s.dsdRate > 0u) {
            "DSD (${Dsd.label(s.dsdRate.toInt())}, ${s.dsdTransport?.name ?: "direct"})"
        } else {
            "PCM ${s.bitResolution}-bit (${s.uacVersion})"
        },
        rate = s.sampleRate.toInt(),
        channels = s.channels.toInt(),
    )
}

/** What still alters the samples on the shared path (nothing on the bit-perfect path). */
private fun AzuroseMobileBackend.alterationU(): String? {
    if (handle.usbDirect) return null
    return when {
        lastDspChain?.peq != null -> "EQ"
        currentGainDb != null && currentGainDb != 0.0 -> "ReplayGain"
        else -> null
    }
}

internal fun AzuroseMobileBackend.currentStreamInfoU(): StreamInfoU {
    val alteration = alterationU()
    return StreamInfoU(
        input = cachedAudioFormatU,
        output = outputFormatU(if (handle.usbDirect) usbController.activeStreamSpec() else null),
        alteration = alteration,
        bitPerfectReasons = BackendPolicies.sharedPathReasonsU(
            direct = handle.usbDirect,
            peqActive = lastDspChain?.peq != null,
            gainDb = currentGainDb,
        ),
    )
}

/** Caches the decoded format (main thread) and optionally reports it to the engine. */
internal fun AzuroseMobileBackend.cacheAudioFormat(format: Format?, emitEvent: Boolean) {
    if (format == null || format.sampleRate <= 0) return
    val info = AudioFormatInfoU(
        format = format.codecs?.takeIf { it.isNotEmpty() }
            ?: format.sampleMimeType?.removePrefix("audio/")?.uppercase()
            ?: "",
        rate = format.sampleRate,
        channels = format.channelCount,
    )
    if (info == cachedAudioFormatU) return
    cachedAudioFormatU = info
    if (emitEvent) emit(backendEvent("stream_info") { streamInfo = currentStreamInfoU() })
}
