package dev.okarin.azurose.playback

import android.util.Log
import uniffi.azurose_bridge.MediaItemU
import uniffi.azurose_bridge.MediaSourceU
import uniffi.azurose_bridge.TrackDetailU
import uniffi.azurose_bridge.trackById
import dev.okarin.azurose.playback.dsd.Dsd

// Load, stream preloader sync, and two-item gapless window helpers extracted from
// AzuroseMobileBackend (CLN-20). Every method keeps the exact threading contract documented on
// AzuroseMobileBackend.

internal fun AzuroseMobileBackend.loadImpl(item: MediaItemU, startMs: ULong, autoplay: Boolean) {
    // A fresh load supersedes any running fade (the engine cancels it too; this sync
    // flag also stops a commit already queued on `main`).
    fadeAborted = true
    pendingAbortReason = null
    // A fresh load supersedes any override recorded for the previous item; overrides
    // recorded after this point belong to this load (see applyLoad).
    pendingSeekMs = null
    pendingPausedOverride = null
    seekGen.incrementAndGet()
    pauseGen.incrementAndGet()
    inFlightAutoplay = autoplay
    val seq = loadSeq.incrementAndGet()
    currentBits = item.bitsPerSample
    currentIsStream = item.source is MediaSourceU.Stream || item.source is MediaSourceU.StreamWithVideo
    val startPositionMs = startMs.toLong().coerceAtLeast(0)
    val loadStartedNs = System.nanoTime()
    // Kick off googlevideo chunk 0 prefill (audio stream or parallel MV head buffers)
    // immediately, overlapping network I/O with metadata dispatch.
    syncStreamPreloaderForSource(item.source)
    // Network streams (ytm:*) are not in the local library store: skip the blocking
    // `trackById` FFI hop on `io` and start ExoPlayer preparation immediately on `main`.
    if (currentIsStream && item.key.startsWith("ytm:")) {
        main.postAtFrontOfQueue {
            if (seq != loadSeq.get()) return@postAtFrontOfQueue // superseded by a newer load
            appliedLoadSeq = seq
            val dispatchMs = (System.nanoTime() - loadStartedNs) / 1_000_000L
            Log.d(AzuroseMobileBackend.TAG, "applyLoad key=${item.key} fast_stream_ms=$dispatchMs")
            applyLoad(item, null, startPositionMs, autoplay, seq)
        }
        return
    }
    // Enrich on IO: the detail (metadata/artwork/replay-gain) needs the blocking
    // trackById twin, which must not run on this (engine) thread.
    io.submit {
        val detail = runCatching { trackById(item.key) }.getOrNull()
        val enrichMs = (System.nanoTime() - loadStartedNs) / 1_000_000L
        // Jump ahead of queued Flutter/snapshot main-thread messages so ExoPlayer starts
        // preparing immediately; `loadSeq` guards stop/pause/seek against out-of-order runs.
        main.postAtFrontOfQueue {
            if (seq != loadSeq.get()) return@postAtFrontOfQueue // superseded by a newer load
            appliedLoadSeq = seq
            val dispatchMs = (System.nanoTime() - loadStartedNs) / 1_000_000L
            Log.d(AzuroseMobileBackend.TAG, "applyLoad key=${item.key} enrich_ms=$enrichMs total_ms=$dispatchMs")
            applyLoad(item, detail, startPositionMs, autoplay, seq)
        }
    }
}

internal fun AzuroseMobileBackend.syncStreamPreloaderForSource(source: MediaSourceU) {
    when (source) {
        is MediaSourceU.Stream -> streamPreloader.setCurrentAudioUrl(
            url = source.url,
            suppressNextPreload = false,
        )
        is MediaSourceU.StreamWithVideo -> streamPreloader.setCurrentVideoUrls(
            videoUrl = source.videoUrl,
            audioUrl = source.audioUrl,
        )
        else -> streamPreloader.setCurrentAudioUrl(
            url = null,
            suppressNextPreload = false,
        )
    }
}

internal fun AzuroseMobileBackend.applyLoad(
    item: MediaItemU,
    detail: TrackDetailU?,
    startPositionMs: Long,
    autoplay: Boolean,
    seq: Int,
) {
    if (released) return // shutdown raced this load; the player is gone
    if (fadeActiveMain) cancelFadeOnMain()
    currentItemKey = item.key
    currentDetail = detail
    currentItemGain = item.gain
    currentIsDsd = detail?.let { Dsd.isDsdRate(it.sampleRate) } ?: false
    fileLoadedKey = null
    lastPolledPositionMs = -1L
    lastEmittedDurationMs = -1L
    cachedAudioFormatU = null
    // Direct USB: if the DAC's hardware clock cannot run the new track natively (or any
    // routed DSD form), drop to shared output before ExoPlayer prepares the USB sink. The
    // session is closed after the USB player is released, so the kernel driver can serve
    // the shared output again (legacy closed/swapped synchronously on UnsupportedRate).
    if (detail != null) {
        val rate = detail.sampleRate
        val channels = detail.channels.takeIf { it > 0 } ?: 2
        // Update the per-track gain before a fallback swap so the shared player gets the
        // new track's stage, and skip carrying/preparing the old window only to replace it.
        currentGainDb = gainDbFor(item.gain, detail)
        if (!BackendPolicies.directUsbAllowsTrack(handle.usbDirect, rate) { usbController.supportsTrack(rate, channels) }) {
            Log.w(AzuroseMobileBackend.TAG, "USB DAC cannot play ${rate}Hz/${channels}ch; falling back to shared output")
            rejectedUsbFormat = UsbFormatKey.of(rate, channels)
            fallbackFromUsb(
                closeSession = true,
                reconnectKernel = true,
                notifyEngine = false,
                reason = "unsupported track format",
                carryWindow = false,
            )
        }
    }
    syncStreamPreloaderForSource(item.source)
    val mediaItem = mediaItemFor(item, detail)
    // A `setNext` recorded after this load began (the engine syncs the next slot right
    // after `load`, while enrichment is in flight) joins the initial window; one from
    // before this load belonged to the previous track and is dropped.
    val window = mutableListOf(mediaItem)
    if (pendingNextSeq == seq && pendingNextItem != null) {
        val nextItem = pendingNextItem!!
        window += mediaItemFor(nextItem, pendingNextDetail)
        windowNextKey = nextItem.key
        streamPreloader.setNextAudioUrl((nextItem.source as? MediaSourceU.Stream)?.url)
    } else {
        clearPendingNext()
        windowNextKey = null
        streamPreloader.setNextAudioUrl(null)
    }
    val exo = handle.exo
    // Overrides recorded while enrichment was in flight (seek/pause during load)
    // win over the load's own start/autoplay (review race fix).
    val effectiveStartMs = pendingSeekMs ?: startPositionMs
    val effectiveAutoplay = pendingPausedOverride?.let { !it } ?: autoplay
    if (pendingSeekMs != null) {
        pendingSeekMs = null
        seekGen.incrementAndGet()
    }
    if (pendingPausedOverride != null) {
        pendingPausedOverride = null
        pauseGen.incrementAndGet()
    }
    // Gain first, then the volume synchronously on `main` before prepare/play: the new
    // item must never sound even a frame at the previous track's ReplayGain attenuation.
    applyReplayGain(item, detail)
    exo.setMediaSources(mediaSources.sourcesFor(window), 0, effectiveStartMs)
    if (!handle.usbDirect) exo.volume = effectiveVolume()
    exo.prepare()
    exo.playWhenReady = effectiveAutoplay
    if (effectiveAutoplay) ensureMediaServiceForPlayback()
    applyVolumeToCurrentPlayer()
    // A previous track may have fallen back to shared because the DAC rejected its format:
    // try Direct USB again for this new track (never retrying a format still cached rejected).
    val retryRate = detail?.sampleRate ?: 0
    val retryChannels = detail?.channels?.takeIf { it > 0 } ?: 2
    if (
        BackendPolicies.shouldRetryDirectUsb(
            usbDirectPreferred,
            handle.usbDirect,
            retryRate,
            retryChannels,
            rejectedUsbFormat,
        )
    ) {
        submitUsb { resyncUsbSession() }
    }
}

internal fun AzuroseMobileBackend.setNextImpl(item: MediaItemU?) {
    // The engine syncs the gapless slot from its own thread; the generation it belongs
    // to is captured now so a sync for a superseded load cannot land in the new window.
    val seqAtCall = loadSeq.get()
    main.post { applySetNext(item, seqAtCall) }
}

/** Records the engine's next slot and installs it in the window when possible (main). */
internal fun AzuroseMobileBackend.applySetNext(item: MediaItemU?, seqAtCall: Int) {
    if (released) return
    if (seqAtCall != loadSeq.get() && seqAtCall != appliedLoadSeq) return // stale sync
    pendingNextItem = item
    pendingNextSeq = seqAtCall
    pendingNextDetail = null
    pendingNextGainDb = item?.let { gainDbFor(it.gain, null) }
    if (item == null) {
        removeWindowNextOnMain()
        return
    }
    if (fadeActiveMain) return // recorded only; applied on fade abort, dropped on commit
    enrichNext(item, seqAtCall)
}

/** Enriches the next item on IO, then installs/replaces it at `currentIndex + 1` (main). */
internal fun AzuroseMobileBackend.enrichNext(item: MediaItemU, seqAtCall: Int) {
    // YTM streams are RAM-only and never live in the local library store: skip the blocking
    // `trackById` FFI hop on `io` and install the gapless next slot + preloader immediately.
    if ((item.source is MediaSourceU.Stream || item.source is MediaSourceU.StreamWithVideo) &&
        item.key.startsWith("ytm:")
    ) {
        if (released || pendingNextItem?.key != item.key || pendingNextSeq != seqAtCall) return
        pendingNextDetail = null
        pendingNextGainDb = gainDbFor(item.gain, null)
        if (appliedLoadSeq == seqAtCall && !fadeActiveMain) {
            installWindowNextOnMain(item, null)
        }
        return
    }
    io.submit {
        val detail = runCatching { trackById(item.key) }.getOrNull()
        main.post {
            if (released || pendingNextItem?.key != item.key || pendingNextSeq != seqAtCall) return@post
            pendingNextDetail = detail
            pendingNextGainDb = gainDbFor(item.gain, detail)
            if (appliedLoadSeq == seqAtCall && !fadeActiveMain) {
                installWindowNextOnMain(item, detail)
            }
        }
    }
}

/** Puts [item] directly after the current timeline item, replacing any previous next. */
internal fun AzuroseMobileBackend.installWindowNextOnMain(item: MediaItemU, detail: TrackDetailU?) {
    val exo = handle.exo
    if (exo.mediaItemCount == 0) return
    if (detail != null) {
        val rate = detail.sampleRate
        val channels = detail.channels.takeIf { it > 0 } ?: 2
        if (!BackendPolicies.directUsbAllowsTrack(handle.usbDirect, rate) { usbController.supportsTrack(rate, channels) }) {
            // ExoPlayer would reconfigure the USB clock inside its gapless transition and
            // fail the sink mid-advance. Withhold the window next; the outgoing track
            // ends cleanly and the engine's next load falls back through applyLoad.
            Log.w(AzuroseMobileBackend.TAG, "USB DAC cannot play next track at ${rate}Hz/${channels}ch gaplessly; not appending")
            removeWindowNextOnMain()
            return
        }
    }
    val ci = exo.currentMediaItemIndex.coerceIn(0, exo.mediaItemCount - 1)
    if (ci > 0) exo.removeMediaItems(0, ci)
    val media = mediaItemFor(item, detail)
    val at = exo.currentMediaItemIndex + 1
    if (exo.mediaItemCount > at) exo.removeMediaItems(at, exo.mediaItemCount)
    exo.addMediaSource(mediaSources.sourceFor(media))
    windowNextKey = item.key
    streamPreloader.setNextAudioUrl((item.source as? MediaSourceU.Stream)?.url)
}

internal fun AzuroseMobileBackend.removeWindowNextOnMain() {
    val exo = handle.exo
    val at = exo.currentMediaItemIndex + 1
    if (exo.mediaItemCount > at) exo.removeMediaItems(at, exo.mediaItemCount)
    windowNextKey = null
    streamPreloader.setNextAudioUrl(null)
}

internal fun AzuroseMobileBackend.clearPendingNext() {
    pendingNextItem = null
    pendingNextSeq = -1
    pendingNextDetail = null
    pendingNextGainDb = null
}
