package dev.okarin.azurose.playback

import android.content.Context
import android.media.AudioManager
import android.os.Build
import android.util.Log
import dev.okarin.azurose.playback.usb.UsbStatus
import java.util.concurrent.Callable
import java.util.concurrent.atomic.AtomicBoolean
import uniffi.azurose_bridge.OutputChangeU
import uniffi.azurose_bridge.OutputErrorU
import uniffi.azurose_bridge.OutputInfoU
import uniffi.azurose_bridge.OutputRequestU

// Output selection, enumeration, volume sync across Shared <-> Direct USB transitions, and legacy
// output-id migration helpers extracted from AzuroseMobileBackend (CLN-20). Every method keeps the
// exact threading contract documented on AzuroseMobileBackend.

internal fun AzuroseMobileBackend.readSystemMediaVolume(): Pair<Float, Boolean> {
    val am = appContext.getSystemService(Context.AUDIO_SERVICE) as? AudioManager
        ?: return 0.5f to false
    return runCatching {
        val min = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            am.getStreamMinVolume(AudioManager.STREAM_MUSIC)
        } else {
            0
        }
        val max = am.getStreamMaxVolume(AudioManager.STREAM_MUSIC)
        val cur = am.getStreamVolume(AudioManager.STREAM_MUSIC)
        val muted = am.isStreamMute(AudioManager.STREAM_MUSIC) || cur <= min
        val span = (max - min).coerceAtLeast(1)
        val frac = ((cur - min).toFloat() / span.toFloat()).coerceIn(0f, 1f)
        frac to muted
    }.getOrElse { 0.5f to false }
}

internal fun AzuroseMobileBackend.syncSystemMediaVolume(
    targetFraction: Float,
    capToCurrent: Boolean,
): Boolean {
    val am = appContext.getSystemService(Context.AUDIO_SERVICE) as? AudioManager ?: return false
    return runCatching {
        val min = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            am.getStreamMinVolume(AudioManager.STREAM_MUSIC)
        } else {
            0
        }
        val max = am.getStreamMaxVolume(AudioManager.STREAM_MUSIC)
        val cur = am.getStreamVolume(AudioManager.STREAM_MUSIC)
        val targetStep = BackendPolicies.sharedSystemStreamStep(
            targetFraction = targetFraction,
            minIndex = min,
            maxIndex = max,
            capToCurrentIndex = if (capToCurrent) cur else null,
        )
        if (targetStep != cur) {
            am.setStreamVolume(AudioManager.STREAM_MUSIC, targetStep, 0)
        }
        true
    }.onFailure {
        Log.w(AzuroseMobileBackend.TAG, "Could not sync STREAM_MUSIC volume: ${it.message}")
    }.getOrDefault(false)
}

/**
 * Matches the DAC's hardware volume to the current effective shared listening level
 * (`STREAM_MUSIC * appVolume`) before switching into Direct USB so toggling bit-perfect never
 * causes a sudden volume jump. When [runOnUsbExecutor] is true, blocks briefly on `usbControl`
 * so the EP0 write completes before the USB player starts; pass false when already running on
 * `usbControl` (e.g. inside `resyncUsbSession`).
 */
internal fun AzuroseMobileBackend.syncDirectVolumeOnEnter(runOnUsbExecutor: Boolean): Float? {
    if (!handle.usbDirect) {
        preDirectAppVolume = lastEngineVolume.coerceIn(0f, 1f)
    }
    if (!usbController.hasHardwareVolume()) {
        return null
    }
    val (sysVol, sysMuted) = readSystemMediaVolume()
    val target = BackendPolicies.directHardwareVolumeFromShared(
        systemFraction = sysVol,
        appVolume = preDirectAppVolume,
        muted = isMuted || sysMuted,
    )
    lastEngineVolume = target
    lastDirectHardwareVolume = target
    val applyVol = {
        usbController.setHardwareVolume(if (isMuted) 0f else target)
        Unit
    }
    if (runOnUsbExecutor) {
        onUsbControlSync(Callable { applyVol() })
    } else {
        applyVol()
    }
    return target
}

/**
 * Syncs Android's `STREAM_MUSIC` and the app software scalar when leaving Direct USB (either via
 * user toggle or physical cable unplug) so returning to shared playback keeps the same loudness.
 */
internal fun AzuroseMobileBackend.syncSharedVolumeOnLeave(unplugged: Boolean): Float {
    val dacVol = (lastDirectHardwareVolume ?: usbVolumeState?.normalized ?: lastEngineVolume)
        .coerceIn(0f, 1f)
    val synced = syncSystemMediaVolume(dacVol, capToCurrent = unplugged)
    val nextAppVol = BackendPolicies.sharedVolumeAfterLeavingDirect(
        dacVolume = dacVol,
        preDirectAppVolume = preDirectAppVolume,
        systemVolumeSynced = synced,
    )
    lastEngineVolume = nextAppVol
    lastDirectHardwareVolume = null
    applyVolumeToCurrentPlayer()
    return nextAppVol
}

internal fun AzuroseMobileBackend.selectOutputImpl(request: OutputRequestU): OutputChangeU {
    isMuted = request.muted
    // Our own menu id is "usb-direct", now a direct id engine-side too (`OutputId::Direct`),
    // so the mode already arrives as "direct"; the id check stays as a belt-and-braces for
    // a shared-mode request that still means our DAC (see outputs()).
    val direct = request.mode == "direct" || request.id == AzuroseMobileBackend.USB_DIRECT_ID
    lastEngineVolume = request.volume.toFloat().coerceIn(0f, 1f)
    usbDirectPreferred = BackendPolicies.nextDirectPreference(
        previous = usbDirectPreferred,
        requestDirect = direct,
        live = request.live,
    )
    if (!direct) {
        val wasDirect = handle.usbDirect
        // Stop the USB sink first and always pause live output switches so leaving Direct USB
        // never plays unexpectedly while the kernel driver reattaches or at a mismatched volume.
        val usbCloseDone = AtomicBoolean(false)
        val swap = swapToShared(
            deferPlaybackUntil = if (request.live) null else usbCloseDone,
            pausePlayback = request.live,
        )
        markUsbTeardownIfLive(swap.swapped, "Leaving USB Direct")
        waitForUsbClose(reconnectKernel = true)
        usbCloseDone.set(true)
        if (!request.live && swap.swapped && swap.wasPlaying) resumeSharedPlayback()
        val syncedVol = if (wasDirect) {
            syncSharedVolumeOnLeave(unplugged = false).toDouble()
        } else {
            applyVolumeToCurrentPlayer()
            null
        }
        return OutputChangeU(status = currentOutputStatus(), volume = syncedVol, muted = null)
    }
    val trackRate = currentDetail?.sampleRate ?: cachedAudioFormatU?.rate ?: 0
    val trackChannels = currentDetail?.channels?.takeIf { it > 0 }
        ?: cachedAudioFormatU?.channels?.takeIf { it > 0 }
        ?: 2
    rejectedUsbFormat = null
    val syncStatus = syncUsbOffMain(trackRate, trackChannels, autoRequestPermission = true)
        ?: throw OutputErrorU.Backend("USB controller unavailable")
    if (syncStatus is UsbStatus.UnsupportedRate) {
        rejectedUsbFormat = UsbFormatKey.of(syncStatus.trackRate, trackChannels)
    }
    return when (val st = syncStatus) {
        is UsbStatus.Ready, is UsbStatus.Active -> {
            // Sync DAC hardware volume to the shared listening level BEFORE activating the USB
            // player, and pause live switches into Direct USB / bit-perfect mode.
            val syncedVol = syncDirectVolumeOnEnter(runOnUsbExecutor = true)
            ensureUsbPlayer(pausePlayback = request.live)
            OutputChangeU(
                status = currentOutputStatus(),
                volume = syncedVol?.toDouble(),
                muted = null,
            )
        }
        is UsbStatus.PermissionRequired -> throw OutputErrorU.Backend(
            "USB permission required for ${st.device}; grant it from the USB dialog",
        )
        is UsbStatus.Failed -> throw OutputErrorU.Backend(st.reason)
        is UsbStatus.UnsupportedRate -> throw OutputErrorU.Backend(
            "USB DAC cannot play ${st.trackRate} Hz",
        )
        else -> {
            // No DAC (anymore): refuse the direct request instead of silently returning a
            // shared-output success. The engine then applies its Direct startup fallback
            // (system output, setting kept) / switch notice — the same semantics as a
            // missing Direct ALSA card on desktop — and `is_direct_output` stops gating
            // crossfade/DSP for a DAC that is not actually playing.
            throw OutputErrorU.Backend("USB DAC not available")
        }
    }
}

internal fun AzuroseMobileBackend.outputsImpl(): List<OutputInfoU> {
    val list = mutableListOf(OutputInfoU(id = "auto", label = "System default", isDirect = false))
    if (usbController.hasOpenSession() || usbController.hasHardwareVolume() || dacPresent()) {
        list += OutputInfoU(id = AzuroseMobileBackend.USB_DIRECT_ID, label = "USB DAC (direct)", isDirect = true)
    }
    return list
}

internal fun AzuroseMobileBackend.savedOutputReplacementImpl(saved: String): String? {
    // `usb-direct` itself is never rewritten here: with no DAC attached, `selectOutput`
    // refuses it and the engine falls back to the system output for this session
    // (`output_override`) while preserving the saved setting for when the DAC returns.
    // Only the legacy `"usb"` spelling migrates to the current id (or `auto`).
    val dacAvailable = usbController.hasOpenSession() || dacPresent()
    return BackendPolicies.savedReplacementFor(saved, dacAvailable)
}
