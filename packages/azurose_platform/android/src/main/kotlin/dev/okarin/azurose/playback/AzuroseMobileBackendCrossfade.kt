package dev.okarin.azurose.playback

import android.os.SystemClock
import androidx.media3.common.C
import androidx.media3.common.Player
import uniffi.azurose_bridge.CrossfadeSwapU
import uniffi.azurose_bridge.MediaItemU
import uniffi.azurose_bridge.MediaSourceU
import uniffi.azurose_bridge.trackById
import dev.okarin.azurose.playback.dsd.Dsd

/**
 * Spare-player equal-power crossfade state machine helpers for [AzuroseMobileBackend].
 * All functions run on the main thread unless documented otherwise.
 */

/** Sets up the spare player for [next] (main thread). Returns whether the fade started. */
internal fun AzuroseMobileBackend.startFadeOnMain(next: MediaItemU, durMs: Long): Boolean {
    if (released || fadeActiveMain) return false
    if (handle.usbDirect || (usbDirectPreferred && usbController.hasOpenSession())) return false
    main.removeCallbacks(spareIdleRelease)
    val spare = ensureSpareOnMain() ?: return false
    fadeActiveMain = true
    fadeInProgress = true
    fadeKey = next.key
    fadeNextItem = next
    fadeNextDetail = null
    fadeNextGainDb = gainDbFor(next.gain, null)
    fadeDurationMs = durMs
    fadeBeginAtMs = SystemClock.elapsedRealtime()
    awaitingSpareReady = true
    spareItemSet = false
    // Enrich off-main (the detail needs the blocking trackById twin); the spare item is
    // set when it lands, still inside the fade window. A loud failure to enrich falls
    // back to the bare item, never to no fade.
    io.submit {
        val detail = runCatching { trackById(next.key) }.getOrNull()
        main.post {
            if (!fadeActiveMain || fadeKey != next.key || fadeAborted) return@post
            fadeNextDetail = detail
            fadeNextGainDb = gainDbFor(next.gain, detail)
            setSpareItemOnMain(next, detail)
        }
    }
    main.removeCallbacks(spareStall)
    main.postDelayed(spareStall, AzuroseMobileBackend.SPARE_READY_TIMEOUT_MS)
    return true
}

internal fun AzuroseMobileBackend.ensureSpareOnMain(): PlayerHandle? {
    main.removeCallbacks(spareIdleRelease)
    val existing = spareHandle
    if (existing != null && existing.usbDirect == handle.usbDirect) return existing
    // Wrong output flavour (or none yet): build the spare to match the main player.
    val created = runCatching { factory.create(handlesAudioFocus = false) }.getOrNull() ?: return null
    created.exo.addListener(spareListener)
    existing?.exo?.removeListener(spareListener)
    existing?.exo?.release()
    spareHandle = created
    return created
}

internal fun AzuroseMobileBackend.setSpareItemOnMain(next: MediaItemU, detail: uniffi.azurose_bridge.TrackDetailU?) {
    if (handle.usbDirect) {
        abandonFadeOnMain("crossfade not available on USB direct output")
        return
    }
    // Engine policy blocks fades while the current track is DSD; defend the incoming
    // track too so a DSD next item can never be decoded/faded on a shared spare.
    val nextRate = detail?.sampleRate ?: 0
    if (nextRate > 0 && Dsd.isDsdRate(nextRate)) {
        abandonFadeOnMain("crossfade not available for DSD")
        return
    }
    val spare = spareHandle ?: return
    val db = fadeNextGainDb ?: 0.0
    spare.replayGain.gain = if (db > 0) Math.pow(10.0, db / 20.0).toFloat() else 1f
    // The spare has its own processors (they cannot be shared between sinks): give it the
    // current PEQ config so the incoming track fades in with the same chain (legacy did
    // the same in `startSpare`).
    applyDspTo(spare, lastDspChain)
    spare.exo.volume = 0f
    spare.exo.setMediaSource(
        mediaSources.sourceFor(mediaItemFor(next, detail)),
        0L,
    )
    spare.exo.prepare()
    spare.exo.playWhenReady = true
    spareItemSet = true
    if (spare.exo.playbackState == Player.STATE_READY && awaitingSpareReady) {
        onSpareReadyOnMain()
    }
}

/** The spare is ready: start (re-base) the curve so it still ends with the outgoing track. */
internal fun AzuroseMobileBackend.onSpareReadyOnMain() {
    awaitingSpareReady = false
    main.removeCallbacks(spareStall)
    val waited = (SystemClock.elapsedRealtime() - fadeBeginAtMs).coerceAtLeast(0L)
    fadeDurationMs = (fadeDurationMs - waited).coerceAtLeast(1L)
    fadeStartedAtMs = SystemClock.elapsedRealtime()
    applyFadeGains(0.0)
    main.removeCallbacks(fadeTicker)
    main.post(fadeTicker)
}

internal fun AzuroseMobileBackend.applyFadeGains(t: Double) {
    val spare = spareHandle ?: return
    val (outVol, inVol) = BackendPolicies.fadeVolumes(
        t = t,
        engineVolume = lastEngineVolume,
        currentGainDb = currentGainDb,
        nextGainDb = fadeNextGainDb,
        muted = isMuted,
    )
    handle.exo.volume = outVol
    spare.exo.volume = inVol
}

/**
 * The fade is over: the spare becomes the main player and the completion is reported
 * (main thread). Returns false without touching playback when there is nothing to commit.
 */
internal fun AzuroseMobileBackend.commitFadeOnMain(): Boolean {
    if (!fadeActiveMain || fadeAborted) return false
    val incoming = spareHandle
    val key = fadeKey
    val nextItem = fadeNextItem
    if (incoming == null || key == null || !spareItemSet) return false
    val positionMs = incoming.exo.currentPosition.coerceAtLeast(0L)
    val durationMs = incoming.exo.duration
    main.removeCallbacks(fadeTicker)
    main.removeCallbacks(spareStall)
    fadeActiveMain = false
    fadeInProgress = false
    awaitingSpareReady = false
    incoming.exo.removeListener(spareListener)
    val outgoing = handle
    handle = incoming
    outgoing.exo.removeListener(playerListener)
    handle.exo.addListener(playerListener)
    // Audio focus moves with the player that is heard: take it on the incoming player
    // before letting the old one go, so abandoning the old focus request cannot pause
    // the new primary (legacy `swapIn`).
    incoming.exo.setAudioAttributes(PlayerFactory.MUSIC, true)
    outgoing.exo.setAudioAttributes(PlayerFactory.MUSIC, false)
    // The outgoing player becomes the spare, silent and empty.
    outgoing.exo.playWhenReady = false
    outgoing.exo.stop()
    outgoing.exo.clearVideoSurface()
    attachVideoSurfaceToHandleOnMain(incoming)
    outgoing.exo.clearMediaItems()
    outgoing.exo.volume = 1f
    outgoing.replayGain.gain = 1f
    outgoing.exo.addListener(spareListener)
    spareHandle = outgoing
    main.removeCallbacks(spareIdleRelease)
    main.postDelayed(spareIdleRelease, AzuroseMobileBackend.SPARE_IDLE_TIMEOUT_MS)
    spareItemSet = false
    currentItemKey = key
    currentDetail = fadeNextDetail
    currentItemGain = nextItem?.gain
    currentBits = nextItem?.bitsPerSample ?: currentBits
    currentGainDb = fadeNextGainDb
    currentIsDsd = fadeNextDetail?.let { Dsd.isDsdRate(it.sampleRate) } ?: false
    currentIsStream = nextItem?.let {
        it.source is MediaSourceU.Stream || it.source is MediaSourceU.StreamWithVideo
    } ?: currentIsStream
    streamPreloader.setCurrentAudioUrl(
        url = (nextItem?.source as? MediaSourceU.Stream)?.url,
        suppressNextPreload = nextItem?.source is MediaSourceU.StreamWithVideo,
    )
    fileLoadedKey = key
    lastPolledPositionMs = -1L
    lastEmittedDurationMs = -1L
    cacheAudioFormat(handle.exo.audioFormat, emitEvent = false)
    // The engine syncs the new current's next itself after the completion lands.
    clearPendingNext()
    windowNextKey = null
    applyDsp(lastDspChain)
    fadeKey = null
    fadeNextItem = null
    fadeNextDetail = null
    fadeNextGainDb = null
    onPlayerSwapped?.invoke(handle.exo)
    lastSessionProjection = currentSessionProjectionOnMain()
    onStateChanged?.invoke()
    emit(
        backendEvent("crossfade_completed") {
            swap = CrossfadeSwapU(
                key = key,
                positionS = positionMs / 1000.0,
                durationS = if (durationMs > 0 && durationMs != C.TIME_UNSET) durationMs / 1000.0 else null,
                stream = currentStreamInfoU(),
            )
        },
    )
    // A very short incoming track may already have played out during the fade: report
    // its end right after the completion so the engine steps past it instead of
    // leaving an ended player current.
    if (handle.exo.playbackState == Player.STATE_ENDED) {
        emit(backendEvent("ended"))
    }
    return true
}

/** Drops the spare, restores the outgoing volume and applies any next recorded mid-fade. */
internal fun AzuroseMobileBackend.cancelFadeOnMain() {
    main.removeCallbacks(fadeTicker)
    main.removeCallbacks(spareStall)
    fadeActiveMain = false
    fadeInProgress = false
    awaitingSpareReady = false
    dropSpareOnMain()
    fadeKey = null
    fadeNextItem = null
    fadeNextDetail = null
    fadeNextGainDb = null
    spareItemSet = false
    if (!handle.usbDirect) handle.exo.volume = effectiveVolume()
    main.post { applyPendingNextOnMain() }
}

internal fun AzuroseMobileBackend.dropSpareOnMain() {
    val spare = spareHandle ?: return
    spare.exo.playWhenReady = false
    spare.exo.stop()
    spare.exo.clearMediaItems()
    spare.exo.volume = 1f
    spare.replayGain.gain = 1f
    main.removeCallbacks(spareIdleRelease)
    main.postDelayed(spareIdleRelease, AzuroseMobileBackend.SPARE_IDLE_TIMEOUT_MS)
}

internal fun AzuroseMobileBackend.releaseSpareOnMain() {
    main.removeCallbacks(spareIdleRelease)
    val spare = spareHandle ?: return
    spareHandle = null
    spareItemSet = false
    spare.exo.removeListener(spareListener)
    spare.exo.clearVideoSurface()
    spare.exo.release()
}

/** A fade that cannot finish: cancel locally and tell the engine to fall back to gapless. */
internal fun AzuroseMobileBackend.abandonFadeOnMain(reason: String) {
    cancelFadeOnMain()
    pendingAbortReason = null
    emit(backendEvent("crossfade_failed") { this.reason = reason })
}

/** Installs a next recorded while a fade was running (main, after the abort landed). */
internal fun AzuroseMobileBackend.applyPendingNextOnMain() {
    if (released || fadeActiveMain) return
    val item = pendingNextItem ?: return
    if (appliedLoadSeq != pendingNextSeq) return
    installWindowNextOnMain(
        item,
        pendingNextDetail ?: run {
            // No enrichment landed during the fade: install bare now (the enrichment
            // runnable, when it lands, replaces the window item in place).
            enrichNext(item, pendingNextSeq)
            null
        },
    )
}
