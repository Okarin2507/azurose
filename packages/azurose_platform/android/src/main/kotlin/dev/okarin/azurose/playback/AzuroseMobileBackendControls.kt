package dev.okarin.azurose.playback

import uniffi.azurose_bridge.DspChainU
import uniffi.azurose_bridge.ForeignCallErrorU
import uniffi.azurose_bridge.MediaItemU
import uniffi.azurose_bridge.UnitU
import uniffi.azurose_bridge.VolumeApplyU

// Transport controls, volume/mute, DSP, poll interval, and crossfade facade extracted from
// AzuroseMobileBackend (CLN-20). Every method keeps the exact threading contract documented on
// AzuroseMobileBackend.

internal fun AzuroseMobileBackend.togglePauseImpl() {
    val seq = loadSeq.get()
    main.post {
        if (seq != loadSeq.get()) return@post // superseded by a newer load or stop
        if (appliedLoadSeq != seq) {
            // Enrichment is still in flight: toggle against the in-flight load's autoplay
            // rather than the previous track/idle `exo.playWhenReady`.
            val currentlyPaused = pendingPausedOverride ?: !inFlightAutoplay
            pendingPausedOverride = !currentlyPaused
        } else {
            val nowPaused = handle.exo.playWhenReady
            if (nowPaused && fadeActiveMain) cancelFadeOnMain()
            handle.exo.playWhenReady = !nowPaused
            pendingPausedOverride = !handle.exo.playWhenReady
        }
    }
}

internal fun AzuroseMobileBackend.seekImpl(positionMs: ULong) {
    val seq = loadSeq.get()
    val gen = seekGen.incrementAndGet()
    val ms = positionMs.toLong().coerceAtLeast(0)
    pendingSeekMs = ms
    main.post {
        if (seq != loadSeq.get() || gen != seekGen.get()) return@post
        if (fadeActiveMain) cancelFadeOnMain()
        handle.exo.seekTo(ms)
    }
}

internal fun AzuroseMobileBackend.stopImpl() {
    fadeAborted = true
    pendingAbortReason = null
    // Invalidate any in-flight load enrichment so it cannot resurrect playback
    // after the stop (review race fix).
    val stopSeq = loadSeq.incrementAndGet()
    pendingSeekMs = null
    pendingPausedOverride = null
    seekGen.incrementAndGet()
    pauseGen.incrementAndGet()
    main.post {
        if (stopSeq != loadSeq.get()) return@post // superseded by a newer load
        if (fadeActiveMain) cancelFadeOnMain()
        clearPendingNext()
        windowNextKey = null
        streamPreloader.clear()
        handle.exo.stop()
    }
}

internal fun AzuroseMobileBackend.setVolumeImpl(linear: Double): VolumeApplyU {
    lastEngineVolume = linear.toFloat().coerceIn(0f, 1f)
    if (handle.usbDirect && usbController.hasHardwareVolume()) {
        lastDirectHardwareVolume = lastEngineVolume
        // EP0 transfers can take ~1 s: never block the coordinator thread on them.
        // While muted the DAC stays at 0; the new level lands on unmute.
        submitUsb {
            usbController.setHardwareVolume(if (isMuted) 0f else lastEngineVolume)
        }
        return VolumeApplyU.APPLIED
    }
    if (handle.usbDirect) {
        // The USB sink never scales samples (bit-perfect): volume is locked at 100%.
        return VolumeApplyU.LOCKED
    }
    applyVolumeToCurrentPlayer()
    return VolumeApplyU.APPLIED
}

internal fun AzuroseMobileBackend.setMuteImpl(muted: Boolean) {
    isMuted = muted
    if (handle.usbDirect && usbController.hasHardwareVolume()) {
        val target = if (muted) 0f else lastEngineVolume
        submitUsb { usbController.setHardwareVolume(target) }
        return
    }
    main.post {
        // Mid-fade the curve owns both volumes (it reads the new mute next tick).
        if (fadeActiveMain) return@post
        handle.exo.volume = effectiveVolume()
    }
}

internal fun AzuroseMobileBackend.setDspImpl(chain: DspChainU) {
    lastDspChain = chain
    main.post { applyDsp(chain) }
}

internal fun AzuroseMobileBackend.setPollIntervalImpl(intervalMs: ULong) {
    pollIntervalMs = intervalMs.toLong().coerceIn(0, 5_000)
    postToMain { syncPollLoopOnMain() }
}

internal fun AzuroseMobileBackend.beginCrossfadeImpl(next: MediaItemU, durationMs: ULong): UnitU {
    // Runs on a wrapper thread (see the trait threading contract): the fade itself is
    // set up on `main` and this call waits (bounded) for that setup only — the curve
    // then advances on the handler. Refusals are failures the engine turns into its
    // gapless fallback; the engine's own policy (same-album, repeat-one, direct) is
    // the primary gate, these checks defend the audio paths fades cannot run on.
    if (released) throw ForeignCallErrorU.Failed("backend released")
    val direct = handle.usbDirect || (usbDirectPreferred && usbController.hasOpenSession())
    val rate = currentDetail?.sampleRate?.takeIf { it > 0 } ?: cachedAudioFormatU?.rate ?: 0
    BackendPolicies.crossfadeBlockedReason(direct, rate, durationMs.toLong())?.let {
        throw ForeignCallErrorU.Failed(it)
    }
    val durMs = durationMs.toLong()
    fadeAborted = false
    pendingAbortReason = null
    var failure: String? = "crossfade could not start"
    val ran = onMainSync { failure = if (startFadeOnMain(next, durMs)) null else failure }
    if (!ran) throw ForeignCallErrorU.Failed("main thread unavailable for crossfade")
    failure?.let { throw ForeignCallErrorU.Failed(it) }
    return UnitU()
}

internal fun AzuroseMobileBackend.cancelCrossfadeImpl(restoreVol: Double, muted: Boolean) {
    // Synchronous abort flag first (a queued commit can still stand down), then the
    // main-thread cleanup in FIFO order with the calls around it.
    fadeAborted = true
    lastEngineVolume = restoreVol.toFloat().coerceIn(0f, 1f)
    isMuted = muted
    main.post {
        // Engine-initiated cancel: the engine already knows, so a pending user-seek/
        // reload abort reason is discharged here rather than emitted twice.
        pendingAbortReason = null
        cancelFadeOnMain()
    }
}
