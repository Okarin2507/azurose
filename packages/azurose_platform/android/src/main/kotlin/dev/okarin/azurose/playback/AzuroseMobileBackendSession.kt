package dev.okarin.azurose.playback

import androidx.media3.common.Player
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import java.util.concurrent.Callable
import java.util.concurrent.RejectedExecutionException
import uniffi.azurose_bridge.EngineCommandU
import uniffi.azurose_bridge.SnapshotU

// EngineEventSink projection and AzurosePlayerHooks transport/volume delegation extracted from
// AzuroseMobileBackend (CLN-20). Every method keeps the exact threading contract documented on
// AzuroseMobileBackend.

internal fun AzuroseMobileBackend.onSnapshotImpl(snapshot: SnapshotU) {
    cachedSnapshot = snapshot
    main.post { notifySessionStateIfChangedOnMain() }
}

internal fun AzuroseMobileBackend.onEngineStoppedImpl() {
    cachedSnapshot = null
    main.post { notifySessionStateIfChangedOnMain() }
}

internal fun AzuroseMobileBackend.currentSessionProjectionOnMain(): SessionStateProjection =
    SessionStateProjection.from(
        snapshot = cachedSnapshot,
        usbDirect = handle.usbDirect,
        usbVolume = usbVolumeState,
    )

internal fun AzuroseMobileBackend.notifySessionStateIfChangedOnMain() {
    val listener = onStateChanged
    if (listener == null) {
        lastSessionProjection = null
        return
    }
    val current = currentSessionProjectionOnMain()
    if (current == lastSessionProjection) return
    lastSessionProjection = current
    listener()
}

internal fun AzuroseMobileBackend.onUserSeekImpl() {
    // A session-player seek bypasses the engine's SeekSeconds (which cancels fades
    // itself): cancel locally and inform the engine, exactly like a failed fade, so
    // its fade state clears and gapless re-arms (legacy `coordinator.onUserSeek()`).
    if (!fadeInProgress) return
    fadeAborted = true
    pendingAbortReason = "seek"
    main.post {
        if (fadeActiveMain) {
            abandonFadeOnMain("seek")
        } else {
            pendingAbortReason = null // the ticker/ended path already reported (or engine cancelled)
        }
    }
}

internal fun AzuroseMobileBackend.setRepeatImpl(mode: Int) {
    val target = when (mode) {
        Player.REPEAT_MODE_ALL -> "all"
        Player.REPEAT_MODE_ONE -> "one"
        else -> "off"
    }
    var current = cachedSnapshot?.repeatMode ?: return
    // The engine exposes only CycleRepeat: walk off->all->one->off to the target.
    repeat(3) {
        if (current == target) return
        sendSafely(EngineCommandU.CYCLE_REPEAT)
        current = BackendPolicies.nextRepeat(current)
    }
}

internal fun AzuroseMobileBackend.setShuffleImpl(enabled: Boolean) {
    val current = cachedSnapshot ?: return
    if (current.shuffle != enabled) sendSafely(EngineCommandU.TOGGLE_SHUFFLE)
}

internal fun AzuroseMobileBackend.setUsbHardwareVolumeImpl(normalized: Float): ListenableFuture<*> {
    val target = normalized.coerceIn(0f, 1f)
    lastEngineVolume = target
    lastDirectHardwareVolume = target
    isMuted = target <= 0f
    emit(
        backendEvent("volume") {
            volume = target.toDouble()
            muted = isMuted
        },
    )
    return try {
        Futures.submit(Callable {
            usbController.setHardwareVolume(target)
            null
        }, usbController.usbControl)
    } catch (_: RejectedExecutionException) {
        Futures.immediateFuture<Any?>(null)
    }
}

internal fun AzuroseMobileBackend.stepUsbHardwareVolumeImpl(delta: Float): ListenableFuture<*> {
    val current = usbVolumeState?.normalized ?: 0.5f
    return setUsbHardwareVolumeImpl(current + delta)
}
