package dev.okarin.azurose.playback

import android.content.Context
import android.util.Log
import java.util.concurrent.Callable
import java.util.concurrent.RejectedExecutionException
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import dev.okarin.azurose.playback.dsd.Dsd
import dev.okarin.azurose.playback.usb.UsbDirectAudioSink
import dev.okarin.azurose.playback.usb.UsbDsdRoute
import dev.okarin.azurose.playback.usb.UsbStatus

/**
 * Direct USB DAC session, fallback, and live player-handle swap helpers for
 * [AzuroseMobileBackend].
 */

internal fun AzuroseMobileBackend.applyUsbSettings() {
    val s = settings ?: return
    usbController.setWarmupMs(s.androidUsbWarmupMs.toInt())
    val newMode = when (s.androidUsbDsdMode) {
        "native" -> dev.okarin.azurose.playback.usb.UsbDsdMode.NATIVE
        "dop" -> dev.okarin.azurose.playback.usb.UsbDsdMode.DOP
        "pcm" -> dev.okarin.azurose.playback.usb.UsbDsdMode.PCM
        else -> dev.okarin.azurose.playback.usb.UsbDsdMode.AUTO
    }
    val modeChanged = usbController.dsdMode != newMode
    if (modeChanged) rejectedUsbFormat = null
    usbController.dsdMode = newMode
    if (handle.usbDirect) {
        postToMain { syncUsbKeepAliveOnMain() }
        // The route decides which renderer/sink config a DSD track needs: re-prepare
        // the current DSD track when the mode changes (legacy rebuilt the primary).
        if (modeChanged && isCurrentTrackDsd()) {
            main.post { if (!released && handle.usbDirect && isCurrentTrackDsd()) rebuildUsbDirectPlayerOnMain() }
        }
    }
}

internal fun AzuroseMobileBackend.isCurrentTrackDsd(): Boolean =
    Dsd.isDsdRate(currentDetail?.sampleRate ?: cachedAudioFormatU?.rate ?: 0)

internal fun AzuroseMobileBackend.resyncUsbSession() {
    // Runs on the USB controller's serial executor. Opens (or recovers) the DAC session
    // after attach / permission grant when the user wants Direct USB; swaps the live
    // player to the USB sink once the session is ready.
    if (released) return
    if (!usbDirectPreferred) {
        if (usbController.hasOpenSession()) {
            if (handle.usbDirect) {
                markUsbTeardownIfLive(ensureSharedPlayer(), "USB preference change")
                main.post { if (!released) emitStatusNow() }
            }
            closeUsbSessionResettingReplayGain(reconnectKernel = true)
        }
        return
    }
    val rate = currentDetail?.sampleRate ?: cachedAudioFormatU?.rate ?: 0
    val channels = currentDetail?.channels?.takeIf { it > 0 }
        ?: cachedAudioFormatU?.channels?.takeIf { it > 0 }
        ?: 2
    if (!handle.usbDirect && rate > 0 && UsbFormatKey.of(rate, channels) == rejectedUsbFormat) return
    val wasDirect = handle.usbDirect
    val st = runCatching {
        usbController.sync(
            enabled = true,
            trackSampleRate = rate,
            trackChannels = channels,
            autoRequestPermission = true,
            close = { closeUsbForSessionChange(it) },
        )
    }.getOrNull()
    if (st is UsbStatus.UnsupportedRate) {
        rejectedUsbFormat = UsbFormatKey.of(st.trackRate, channels)
    }
    if (st is UsbStatus.Ready || st is UsbStatus.Active) {
        rejectedUsbFormat = null
        // Sync DAC hardware volume while still on the serial USB executor, before swapping
        // into Direct USB on `main`.
        val syncedVol = if (!handle.usbDirect) {
            syncDirectVolumeOnEnter(runOnUsbExecutor = false)
        } else {
            null
        }
        main.post {
            if (released || !usbDirectPreferred) return@post
            if (!usbController.hasOpenSession()) return@post
            // The track may have changed while the sync ran on the USB executor: check
            // the active track's exact (rate, channels) before starting the USB player.
            val activeRate = currentDetail?.sampleRate ?: cachedAudioFormatU?.rate ?: 0
            val activeChannels = currentDetail?.channels?.takeIf { it > 0 }
                ?: cachedAudioFormatU?.channels?.takeIf { it > 0 }
                ?: 2
            when (
                BackendPolicies.usbReadyAction(activeRate, activeChannels) { r, c ->
                    usbController.supportsTrack(r, c)
                }
            ) {
                UsbReadyAction.UseUsbPlayer -> {
                    ensureUsbPlayer(pausePlayback = !wasDirect)
                    if (syncedVol != null) {
                        emit(
                            backendEvent("volume") {
                                volume = syncedVol.toDouble()
                                muted = isMuted
                            },
                        )
                    }
                    emitStatusNow()
                }
                UsbReadyAction.CloseSession -> {
                    if (activeRate > 0) {
                        rejectedUsbFormat = UsbFormatKey.of(activeRate, activeChannels)
                    }
                    Log.w(
                        AzuroseMobileBackend.TAG,
                        "USB DAC cannot play ${activeRate}Hz/${activeChannels}ch; closing session",
                    )
                    if (handle.usbDirect) {
                        fallbackFromUsb(
                            closeSession = true,
                            reconnectKernel = true,
                            notifyEngine = false,
                            reason = "unsupported track format",
                        )
                    } else {
                        submitUsb { closeUsbSessionResettingReplayGain(reconnectKernel = true) }
                        emitStatusNow()
                    }
                }
            }
        }
    } else if (wasDirect && !handle.usbDirect) {
        // sync's close callback released the USB player (device vanished or format
        // unsupported): report the fallback so the engine's direct status is cleared.
        main.post { if (!released) emitStatusNow() }
    } else if (handle.usbDirect && !usbController.hasOpenSession()) {
        main.post {
            if (!released && handle.usbDirect && !usbController.hasOpenSession()) {
                fallbackFromUsb(
                    closeSession = false,
                    reconnectKernel = true,
                    notifyEngine = false,
                    reason = "USB session unavailable",
                )
            }
        }
    }
}

/**
 * Runs the USB session sync on the controller's serial executor (which owns every claim,
 * close, detach and EP0 volume transfer) and waits briefly for its result. Used by
 * `selectOutput`, which is called on an engine worker thread, never by `resyncUsbSession`
 * (which already runs on that executor).
 */
internal fun AzuroseMobileBackend.syncUsbOffMain(
    trackRate: Int,
    trackChannels: Int,
    autoRequestPermission: Boolean,
): UsbStatus? {
    val task = Callable {
        runCatching {
            usbController.sync(
                enabled = true,
                trackSampleRate = trackRate,
                trackChannels = trackChannels,
                autoRequestPermission = autoRequestPermission,
                close = { closeUsbForSessionChange(it) },
            )
        }.getOrNull()
    }
    return onUsbControlSync(task)
}

/** Runs [task] on the serial USB executor and waits briefly for its result. */
internal fun <T> AzuroseMobileBackend.onUsbControlSync(task: Callable<T>): T? = try {
    usbController.usbControl.submit(task).get(AzuroseMobileBackend.USB_CONTROL_TIMEOUT_S, TimeUnit.SECONDS)
} catch (_: RejectedExecutionException) {
    runCatching { task.call() }.getOrNull()
} catch (_: Exception) {
    null
}

/**
 * Closes the USB session after releasing any USB player streaming through it (legacy
 * closeUsbFirst ordering): the sink stops writing before the driver and kernel reattach.
 */
internal fun AzuroseMobileBackend.closeUsbForSessionChange(reconnectKernel: Boolean) {
    if (handle.usbDirect) {
        markUsbTeardownIfLive(ensureSharedPlayer(), "USB session change")
    }
    closeUsbSessionResettingReplayGain(reconnectKernel)
}

/**
 * If the shared-player swap timed out while the USB handle is still live, log and mark
 * the close as planned teardown so a late sink error does not race a second fallback.
 * The swap block queued by `onMainSync` still runs before the posted clear.
 */
internal fun AzuroseMobileBackend.markUsbTeardownIfLive(swapped: Boolean, context: String) {
    if (swapped || !handle.usbDirect) return
    Log.w(AzuroseMobileBackend.TAG, "$context: shared player swap timed out; marking USB teardown before close")
    usbTeardownInProgress = true
    main.post { usbTeardownInProgress = false }
}

/** Closes the open USB session, resetting the DAC ReplayGain offset first when it applies. */
internal fun AzuroseMobileBackend.closeUsbSessionResettingReplayGain(reconnectKernel: Boolean) {
    if (BackendPolicies.shouldResetUsbReplayGainBeforeClose(reconnectKernel, usbController.hasHardwareVolume())) {
        runCatching { usbController.setReplayGainDb(0f) }
            .onFailure { Log.w(AzuroseMobileBackend.TAG, "USB ReplayGain reset before close failed: ${it.message}") }
    }
    usbController.closeSession(reconnectKernel)
}

/** Waits briefly on the USB executor for a close to release the DAC and reattach the kernel. */
internal fun AzuroseMobileBackend.waitForUsbClose(reconnectKernel: Boolean) {
    val task = Callable { closeUsbSessionResettingReplayGain(reconnectKernel) }
    val done = try {
        usbController.usbControl.submit(task).get(AzuroseMobileBackend.USB_CONTROL_TIMEOUT_S, TimeUnit.SECONDS)
        true
    } catch (_: RejectedExecutionException) {
        runCatching { task.call() }.isSuccess
    } catch (_: Exception) {
        false
    }
    if (!done) Log.w(AzuroseMobileBackend.TAG, "USB session close did not finish in time")
}

internal fun AzuroseMobileBackend.onUsbDetachedWhileActive() {
    if (!handle.usbDirect) return
    Log.i(AzuroseMobileBackend.TAG, "USB DAC detached while direct; pausing and falling back to shared output")
    fallbackFromUsb(
        closeSession = usbController.hasOpenSession(),
        reconnectKernel = false,
        notifyEngine = false,
        reason = "USB DAC detached",
        pausePlayback = true,
        unplugged = true,
    )
}

/**
 * Leaves Direct USB cleanly: swaps to the shared player, releases the DAC session (and
 * its exclusive claim) on the USB executor, syncs shared volume, then reports the shared status
 * to the engine; optional `output` error lets the engine retry/reload on the shared path.
 */
internal fun AzuroseMobileBackend.fallbackFromUsb(
    closeSession: Boolean,
    reconnectKernel: Boolean,
    notifyEngine: Boolean,
    reason: String,
    carryWindow: Boolean = true,
    pausePlayback: Boolean = false,
    unplugged: Boolean = false,
) {
    if (released) return
    val wasDirect = handle.usbDirect
    if (wasDirect) {
        markUsbTeardownIfLive(
            ensureSharedPlayer(carryWindow = carryWindow, pausePlayback = pausePlayback),
            "USB fallback",
        )
    } else if (pausePlayback) {
        main.post { pausePlaybackForOutputChangeOnMain() }
    }
    if (closeSession) submitUsb { closeUsbSessionResettingReplayGain(reconnectKernel) }
    if (wasDirect) {
        val syncedVol = syncSharedVolumeOnLeave(unplugged = unplugged)
        emit(
            backendEvent("volume") {
                volume = syncedVol.toDouble()
                muted = isMuted
            },
        )
    }
    emitStatusNow()
    if (unplugged) {
        emit(backendEvent("devices") { devices = outputsImpl() })
    }
    if (notifyEngine) {
        emit(
            backendEvent("error") {
                key = currentItemKey
                this.reason = reason
                errorKind = "output"
            },
        )
    }
}

internal fun AzuroseMobileBackend.emitStatusNow() {
    emit(backendEvent("status") { status = currentOutputStatus() })
    onStateChanged?.invoke()
}

internal fun AzuroseMobileBackend.dacPresent(): Boolean {
    if (usbController.hasOpenSession()) return true
    // Cheap descriptor probe only; a full session open (EP0 work) is selectOutput's
    // job on its worker thread.
    val manager = appContext.getSystemService(Context.USB_SERVICE) as? android.hardware.usb.UsbManager
        ?: return false
    return dev.okarin.azurose.playback.usb.selectAudioDacDevice(manager.deviceList.values) != null
}

// ----------------------------------------------------------------------------------
// Player/handle management (main thread)
// ----------------------------------------------------------------------------------

internal fun AzuroseMobileBackend.ensureUsbPlayer(pausePlayback: Boolean = false) {
    if (handle.usbDirect) return
    val swapped = onMainSync {
        swapHandle(
            createUsbHandle(),
            playWhenReadyOverride = if (pausePlayback) false else null,
        )
        syncUsbKeepAliveOnMain()
    }
    if (!swapped) Log.w(AzuroseMobileBackend.TAG, "USB player swap did not run on the main thread in time")
}

internal fun AzuroseMobileBackend.ensureSharedPlayer(
    carryWindow: Boolean = true,
    pausePlayback: Boolean = false,
): Boolean {
    val result = swapToShared(carryWindow = carryWindow, pausePlayback = pausePlayback)
    if (!result.swapped) Log.w(AzuroseMobileBackend.TAG, "shared player swap did not run on the main thread in time")
    return result.swapped
}

/**
 * Swaps a Direct USB handle to the shared player. With [deferPlaybackUntil] the shared player
 * is prepared with playback held while `deferPlaybackUntil.get()` is `false`, until the caller
 * releases the DAC, flips the flag, and calls [resumeSharedPlayback] — system output must not
 * start on a still-detached USB DAC, and if the main-thread swap runs late after a timeout the
 * flipped flag avoids leaving playback silently paused. When [pausePlayback] is true, playback
 * always stays paused across the swap.
 */
internal fun AzuroseMobileBackend.swapToShared(
    carryWindow: Boolean = true,
    deferPlaybackUntil: AtomicBoolean? = null,
    pausePlayback: Boolean = false,
): SharedSwapResult {
    if (!handle.usbDirect) return SharedSwapResult(swapped = true, wasPlaying = false)
    var wasPlaying = false
    var swapped = false
    val ran = onMainSync {
        val old = handle
        if (old.usbDirect) {
            wasPlaying = old.exo.playWhenReady
            val holdPaused = pausePlayback || (deferPlaybackUntil != null && !deferPlaybackUntil.get())
            swapHandle(
                factory.create(handlesAudioFocus = false),
                carryWindow = carryWindow,
                playWhenReadyOverride = if (holdPaused) false else null,
            )
            keepAlive.stop()
            swapped = true
        }
    }
    if (!ran) return SharedSwapResult(swapped = false, wasPlaying = false)
    return SharedSwapResult(
        swapped = swapped || !handle.usbDirect,
        wasPlaying = !pausePlayback && deferPlaybackUntil != null && wasPlaying,
    )
}

internal fun AzuroseMobileBackend.resumeSharedPlayback() {
    val resumed = onMainSync {
        if (!handle.usbDirect) handle.exo.playWhenReady = true
    }
    if (!resumed) Log.w(AzuroseMobileBackend.TAG, "shared playback did not resume on the main thread in time")
}

/** Rebuilds the USB direct player (main), e.g. after the DSD routing mode changed. */
internal fun AzuroseMobileBackend.rebuildUsbDirectPlayerOnMain() {
    if (released || !handle.usbDirect) return
    val rate = currentDetail?.sampleRate ?: cachedAudioFormatU?.rate ?: 0
    val channels = currentDetail?.channels?.takeIf { it > 0 }
        ?: cachedAudioFormatU?.channels?.takeIf { it > 0 }
        ?: 2
    if (
        BackendPolicies.usbReadyAction(rate, channels) { r, c -> usbController.supportsTrack(r, c) } ==
        UsbReadyAction.CloseSession
    ) {
        Log.w(
            AzuroseMobileBackend.TAG,
            "USB DAC cannot play ${rate}Hz/${channels}ch after DSD mode change; falling back",
        )
        if (rate > 0) rejectedUsbFormat = UsbFormatKey.of(rate, channels)
        fallbackFromUsb(
            closeSession = true,
            reconnectKernel = true,
            notifyEngine = false,
            reason = "unsupported track format",
        )
        return
    }
    usbController.invalidateStreamSpec()
    swapHandle(createUsbHandle(), playWhenReadyOverride = false)
    syncUsbKeepAliveOnMain()
    // Status is emitted when the rebuilt sink configures its new stream
    // (onStreamConfigured), never with the old route's stale OutputStatusU.
}

/** Builds a [UsbDirectAudioSink]-backed player, DSD decimation bound to the DAC's PCM route. */
internal fun AzuroseMobileBackend.createUsbHandle(): PlayerHandle {
    val sink = UsbDirectAudioSink(
        driverProvider = { usbController.activeDriver() },
        sourceBitsProvider = { currentBits },
        powerStateProvider = { describePowerState() },
        dsdRoute = { rate, channels -> usbController.dsdRoute(rate, channels) },
        onStreamConfigured = { spec ->
            usbController.onStreamConfigured(spec)
            main.post {
                if (!released) {
                    emitStatusNow()
                }
            }
        },
        onStreamError = { err ->
            Log.e(AzuroseMobileBackend.TAG, "USB stream error", err)
            main.post { onUsbStreamError(err) }
        },
    )
    return factory.create(
        handlesAudioFocus = false,
        usbDirectSink = sink,
        // A DSD track that cannot be sent as native DSD/DoP is decoded to the PCM rate the
        // DAC's own rate table accepts (not the shared-output 176.4 kHz default).
        dsdPcmRate = { rate, channels ->
            (usbController.dsdRoute(rate, channels) as? UsbDsdRoute.Pcm)?.rate ?: 0
        },
    )
}

internal fun AzuroseMobileBackend.onUsbStreamError(err: Throwable) {
    if (released) return
    if (usbTeardownInProgress) {
        Log.w(AzuroseMobileBackend.TAG, "Ignoring USB sink error during planned session teardown", err)
        return
    }
    if (!handle.usbDirect) return // a released player's sink failing late: not ours anymore
    val kind = BackendPolicies.classifyUsbStreamFailure(err, usbController.hasOpenSession())
    // Cache the exact failing format before falling back so a later load does not loop
    // reopening the DAC for the same rejected track.
    BackendPolicies.rejectedFormatForStreamFailure(kind, currentTrackFormatKey())?.let {
        rejectedUsbFormat = it
    }
    Log.e(AzuroseMobileBackend.TAG, "USB direct sink failed ($kind); falling back to shared output", err)
    when (kind) {
        UsbStreamFailureKind.Disconnected -> fallbackFromUsb(
            closeSession = true,
            reconnectKernel = false,
            notifyEngine = false,
            reason = "USB DAC disconnected",
            pausePlayback = true,
            unplugged = true,
        )
        UsbStreamFailureKind.UnsupportedRate -> fallbackFromUsb(
            closeSession = true,
            reconnectKernel = true,
            // The current track keeps playing from the swapped shared player; no engine
            // retry/reload is needed (the status event clears direct_active instead).
            notifyEngine = false,
            reason = err.message ?: "unsupported USB format",
            pausePlayback = true,
        )
        UsbStreamFailureKind.BackendFailed -> fallbackFromUsb(
            closeSession = true,
            reconnectKernel = true,
            notifyEngine = false,
            reason = err.message ?: "USB stream error",
            pausePlayback = true,
        )
    }
}

/** The current track's format as cached in the rejected-format cache (from metadata only). */
internal fun AzuroseMobileBackend.currentTrackFormatKey(): UsbFormatKey? {
    val rate = currentDetail?.sampleRate?.takeIf { it > 0 }
        ?: cachedAudioFormatU?.rate?.takeIf { it > 0 }
        ?: return null
    val channels = currentDetail?.channels?.takeIf { it > 0 }
        ?: cachedAudioFormatU?.channels?.takeIf { it > 0 }
        ?: 2
    return UsbFormatKey.of(rate, channels)
}

